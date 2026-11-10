use super::{
    TransactionOperation, TransactionPlan, TransactionSummary, TransactionVersionResult,
    TransactionXmlLimits, TransactionXmlNode, V100, V110, Version, WfsError, is_wfs20,
    public_feature_id, transaction_response_for_version,
};

/// Correlation labels committed with the transaction result, independently of its data IDs.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TransactionHandles {
    pub transaction: Option<String>,
    pub insertions: Vec<InsertHandleBatch>,
}

/// Consecutive inserts with one generation mode use the first operation's label.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct InsertHandleBatch {
    pub count: u64,
    pub handle: Option<String>,
}

impl TransactionHandles {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.transaction.is_none() && self.insertions.iter().all(|batch| batch.handle.is_none())
    }

    pub(super) fn from_xml(
        root: &TransactionXmlNode,
        version: Version,
        limits: TransactionXmlLimits,
    ) -> Result<Self, WfsError> {
        let mut result = Self {
            transaction: parsed_handle(root, limits)?,
            insertions: Vec::new(),
        };
        let mut previous_mode = None;
        for operation in &root.children {
            let handle = parsed_handle(operation, limits)?;
            if operation.name != "Insert" {
                previous_mode = None;
                continue;
            }
            // The reference batches consecutive Insert elements across type names.
            // Only WFS1.1 exposes the generation option to that batching decision.
            let mode = if version == V110 {
                operation
                    .attributes
                    .get("idgen")
                    .map_or("GenerateNew", String::as_str)
            } else {
                "GenerateNew"
            };
            let count =
                u64::try_from(operation.children.len()).map_err(|_| WfsError::InvalidQuery)?;
            if previous_mode == Some(mode) {
                let batch = result.insertions.last_mut().ok_or(WfsError::InvalidQuery)?;
                batch.count = batch
                    .count
                    .checked_add(count)
                    .ok_or(WfsError::InvalidQuery)?;
            } else {
                result.insertions.push(InsertHandleBatch { count, handle });
            }
            previous_mode = Some(mode);
        }
        if result.insertions.iter().all(|batch| batch.handle.is_none()) {
            result.insertions.clear();
        }
        Ok(result)
    }

    pub(super) fn insertion(&self, index: usize) -> Option<&str> {
        let index = u64::try_from(index).ok()?;
        let mut start = 0_u64;
        for batch in &self.insertions {
            let end = start.checked_add(batch.count)?;
            if index < end {
                return batch.handle.as_deref();
            }
            start = end;
        }
        None
    }

    fn validate(&self, count: u64, version: Version, limit: usize) -> Result<(), WfsError> {
        let mut size = 0_usize;
        if let Some(value) = &self.transaction {
            let bytes = attribute_size(value)?;
            if version == V100 {
                size = bytes;
            }
        }
        let mut total = 0_u64;
        for batch in &self.insertions {
            if batch.count == 0 {
                return Err(WfsError::InvalidQuery);
            }
            total = total
                .checked_add(batch.count)
                .ok_or(WfsError::InvalidQuery)?;
            if let Some(value) = &batch.handle {
                let count = usize::try_from(batch.count).map_err(|_| WfsError::OutputLimit)?;
                size = size
                    .checked_add(
                        attribute_size(value)?
                            .checked_mul(count)
                            .ok_or(WfsError::OutputLimit)?,
                    )
                    .ok_or(WfsError::OutputLimit)?;
            }
        }
        if !self.insertions.is_empty() && total != count {
            return Err(WfsError::InvalidQuery);
        }
        if size > limit {
            return Err(WfsError::OutputLimit);
        }
        Ok(())
    }
}

fn parsed_handle(
    node: &TransactionXmlNode,
    limits: TransactionXmlLimits,
) -> Result<Option<String>, WfsError> {
    let Some(value) = node.attributes.get("handle") else {
        return Ok(None);
    };
    if value.len() > limits.max_input_bytes {
        return Err(WfsError::InvalidQuery);
    }
    attribute_size(value)?;
    Ok(Some(value.clone()))
}

fn attribute_size(value: &str) -> Result<usize, WfsError> {
    value.chars().try_fold(10_usize, |size, value| {
        if !matches!(value, '\t' | '\n' | '\r')
            && (value < '\u{20}' || matches!(value, '\u{fffe}' | '\u{ffff}'))
        {
            return Err(WfsError::InvalidQuery);
        }
        let bytes = match value {
            '"' | '\'' => 6,
            '&' | '\r' | '\n' => 5,
            '<' | '>' | '\t' => 4,
            _ => value.len_utf8(),
        };
        size.checked_add(bytes).ok_or(WfsError::OutputLimit)
    })
}

pub(super) fn write_attribute(output: &mut String, value: Option<&str>) -> Result<(), WfsError> {
    let Some(value) = value else { return Ok(()) };
    attribute_size(value)?;
    output.push_str(" handle=\"");
    for value in value.chars() {
        match value {
            '\r' => output.push_str("&#13;"),
            '\n' => output.push_str("&#10;"),
            '\t' => output.push_str("&#9;"),
            _ => super::escape_xml(output, value.encode_utf8(&mut [0; 4])),
        }
    }
    output.push('"');
    Ok(())
}

pub(super) fn validate_response(
    summary: &TransactionSummary,
    version: Version,
    limit: usize,
) -> Result<(), WfsError> {
    let count = if summary.inserted_versions.is_empty() {
        summary.inserted_ids.len()
    } else {
        summary.inserted_versions.len()
    };
    summary.handles.validate(
        u64::try_from(count).map_err(|_| WfsError::OutputLimit)?,
        version,
        limit,
    )
}

pub(super) fn validate_plan(plan: &TransactionPlan) -> Result<(), WfsError> {
    let count = plan.operations.iter().try_fold(0_u64, |count, operation| {
        let additional = match operation {
            TransactionOperation::Insert { features, .. } => {
                u64::try_from(features.len()).map_err(|_| WfsError::InvalidQuery)?
            }
            _ => 0,
        };
        count.checked_add(additional).ok_or(WfsError::InvalidQuery)
    })?;
    plan.handles.validate(count, plan.version, usize::MAX)
}

pub(super) fn validate_plan_budget(plan: &TransactionPlan) -> Result<(), WfsError> {
    let Some(limit) = plan.response_limit else {
        return Ok(());
    };
    let count = plan
        .handles
        .insertions
        .iter()
        .try_fold(0_u64, |total, batch| {
            total.checked_add(batch.count).ok_or(WfsError::InvalidQuery)
        })?;
    plan.handles.validate(count, plan.version, limit)
}

pub(super) fn check_before_commit(
    summary: &TransactionSummary,
    plan: &TransactionPlan,
    versioned: bool,
) -> Result<(), WfsError> {
    let Some(limit) = plan.response_limit else {
        return Ok(());
    };
    if !versioned || !is_wfs20(plan.version) {
        return transaction_response_for_version(summary, plan.version, limit).map(|_| ());
    }
    // History annotations are applied after commit. Bound their longest possible
    // counter representation before commit instead of returning an unencodable success.
    let mut projected = summary.clone();
    projected.inserted_versions = projected
        .inserted_ids
        .iter()
        .map(|id| projected_version(id))
        .collect();
    for operation in &plan.operations {
        let (query, target) = match operation {
            TransactionOperation::Update { query, .. } => (query, &mut projected.updated_versions),
            TransactionOperation::Replace { query, .. } => {
                (query, &mut projected.replaced_versions)
            }
            _ => continue,
        };
        if let Some(tastegeo_datastore_api::Predicate::ResourceId(id)) = &query.predicate {
            target.push(projected_version(&public_feature_id(&query.type_name, id)));
        }
    }
    transaction_response_for_version(&projected, plan.version, limit).map(|_| ())
}

fn projected_version(id: &str) -> TransactionVersionResult {
    let rid = format!("{id}-v{}", u64::MAX);
    TransactionVersionResult {
        previous_rid: Some(rid.clone()),
        rid,
        version: u64::MAX,
    }
}
