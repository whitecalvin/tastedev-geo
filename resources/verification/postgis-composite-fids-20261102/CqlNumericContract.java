import org.geotools.filter.text.ecql.ECQL;
import org.geotools.api.filter.PropertyIsEqualTo;

/** Fixed-runtime scalar literal types, without a database or server mutation. */
public final class CqlNumericContract {
    public static void main(String[] args) {
        for (String text : new String[] {
            "9007199254740993", "9007199254740993.0", "18446744073709551617",
            "0.12345678901234567890123456789", "-9223372036854775808", "2.0"
        }) {
            try {
                var filter = (PropertyIsEqualTo) ECQL.toFilter("amount = " + text);
                Object value = filter.getExpression2().evaluate(null);
                System.out.println(text + " | " + value.getClass().getName() + " | " + value);
            } catch (Exception error) {
                System.out.println(text + " | ERROR | " + error.getClass().getName());
            }
        }
    }
}
