\connect cite_wfs20

SET ROLE cite;

-- PostgreSQL date has no stored offset. The WFS full-applicability profile assigns these
-- deterministic calendar dates the UTC zone, and the native GML serializer emits the valid
-- xsd:date lexical form YYYY-MM-DDZ. dateTimeProperty remains offset-bearing timestamptz.

ALTER TABLE public."AggregateGeoFeature"
    ADD COLUMN "dateTimeProperty" timestamp with time zone,
    ADD COLUMN "dateProperty" date;
UPDATE public."AggregateGeoFeature"
SET "dateTimeProperty" = CASE id
        WHEN 'f005' THEN '2006-01-05 12:00:00+00'::timestamptz
        WHEN 'f009' THEN '2006-03-09 12:00:00+00'::timestamptz
        WHEN 'f010' THEN '2006-06-10 12:00:00+00'::timestamptz
        ELSE '2006-09-16 12:00:00+00'::timestamptz
    END,
    "dateProperty" = CASE id
        WHEN 'f005' THEN '2006-01-05'::date
        WHEN 'f009' THEN '2006-03-09'::date
        WHEN 'f010' THEN '2006-06-10'::date
        ELSE '2006-09-16'::date
    END;
UPDATE public."AggregateGeoFeature" SET identifier = NULL WHERE id = 'f016';
UPDATE public."AggregateGeoFeature" SET "dateProperty" = NULL WHERE id = 'f016';

ALTER TABLE public."EntitéGénérique"
    ADD COLUMN "dateTimeProperty" timestamp with time zone,
    ADD COLUMN "dateProperty" date;
UPDATE public."EntitéGénérique"
SET "dateTimeProperty" = CASE id
        WHEN 'f004' THEN '2006-02-04 12:00:00+00'::timestamptz
        WHEN 'f007' THEN '2006-05-07 12:00:00+00'::timestamptz
        ELSE '2006-08-17 12:00:00+00'::timestamptz
    END,
    "dateProperty" = CASE id
        WHEN 'f004' THEN '2006-02-04'::date
        WHEN 'f007' THEN '2006-05-07'::date
        ELSE '2006-08-17'::date
    END;
UPDATE public."EntitéGénérique" SET identifier = NULL WHERE id = 'f017';
UPDATE public."EntitéGénérique" SET "dateProperty" = NULL WHERE id = 'f017';
