import java.util.*;
import tools.jackson.databind.ObjectMapper;
import org.geotools.jdbc.*;
import org.geotools.data.postgis.PostgisNGDataStoreFactory;

/** Read-only comparison of hidden key metadata and complete feature identities. */
public class FidVisibilityContract {
    public static void main(String[] args) throws Exception {
        ObjectMapper json = new ObjectMapper();
        for (boolean exposed : List.of(false, true)) {
            Map<String,Object> params = new HashMap<>();
            params.put("dbtype", "postgis"); params.put("host", "127.0.0.1");
            params.put("port", Integer.parseInt(args[0]));
            params.put("database", "tastegeo_composite_20261102");
            params.put("schema", "composite"); params.put("user", "store_app");
            params.put("Expose primary keys", exposed);
            JDBCDataStore store = new PostgisNGDataStoreFactory().createDataStore(params);
            try {
                for (String table : List.of("assets", "uuid_assets", "numeric_assets")) {
                    var schema = store.getSchema(table);
                    PrimaryKey key = store.getPrimaryKey(schema);
                    List<String> ids = new ArrayList<>();
                    try (var reader = store.getFeatureReader(new org.geotools.api.data.Query(table), org.geotools.api.data.Transaction.AUTO_COMMIT)) {
                        while (reader.hasNext()) ids.add(reader.next().getID());
                    }
                    Collections.sort(ids);
                    Map<String,Object> result = new LinkedHashMap<>();
                    result.put("table", table); result.put("exposed", exposed);
                    result.put("attributes", schema.getAttributeDescriptors().stream().map(d -> d.getLocalName()).toList());
                    result.put("keyOrder", key.getColumns().stream().map(PrimaryKeyColumn::getName).toList());
                    result.put("keyTypes", key.getColumns().stream().map(c -> c.getType().getName()).toList());
                    result.put("featureIds", ids);
                    System.out.println(json.writeValueAsString(result));
                }
            } finally { store.dispose(); }
        }
    }
}
