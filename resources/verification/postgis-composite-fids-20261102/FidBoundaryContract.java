import java.util.*;
import java.lang.reflect.*;
import tools.jackson.databind.ObjectMapper;
import org.geotools.jdbc.*;
import org.geotools.data.postgis.PostgisNGDataStoreFactory;

/** Read-only identity codec probe against the frozen original runtime. */
public class FidBoundaryContract {
    public static void main(String[] args) throws Exception {
        Map<String,Object> params = new HashMap<>();
        params.put("dbtype","postgis"); params.put("host","127.0.0.1");
        params.put("port",Integer.parseInt(args[0]));
        params.put("database","tastegeo_composite_20261102"); params.put("schema","composite");
        params.put("user","store_app"); params.put("Expose primary keys",true);
        JDBCDataStore store = new PostgisNGDataStoreFactory().createDataStore(params);
        try {
            PrimaryKey key = store.getPrimaryKey(store.getSchema("assets"));
            Method encode = JDBCDataStore.class.getDeclaredMethod("encodeFID",List.class);
            encode.setAccessible(true);
            ObjectMapper json = new ObjectMapper();
            for (String component : List.of("north","north east","서울","é"," leading ","a+b","a%20b","a%2Bb","a,b","a/b","a?b","a#b","a&b","a'b","a\"b","a:b","a.b","","a\tb")) {
                Map<String,Object> result = new LinkedHashMap<>();
                String id = "assets." + encode.invoke(null,List.of(component,7L));
                result.put("component",component); result.put("publicFid",id);
                try {
                    List<Object> decoded = JDBCDataStore.decodeFID(key,id,true);
                    result.put("decoded",decoded);
                    result.put("roundTrip",decoded.size()==2 && component.equals(String.valueOf(decoded.get(0))) && "7".equals(String.valueOf(decoded.get(1))));
                } catch (Exception error) {
                    result.put("error",error.getClass().getSimpleName());
                    result.put("roundTrip",false);
                }
                System.out.println(json.writeValueAsString(result));
            }
        } finally { store.dispose(); }
    }
}
