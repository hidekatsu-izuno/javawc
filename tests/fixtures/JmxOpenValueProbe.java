import java.io.InvalidObjectException;
import java.lang.reflect.Method;
import java.util.List;
import javax.management.openmbean.*;

public class JmxOpenValueProbe {
    public enum State { READY }
    public interface View {
        List<State>[] getArray();
        List<State>[] getAbsent();
        State getUnknown();
        State getWrong();
        List<State> getNested();
        List<?> getWildcard();
        List getRaw();
        List<?> getEmpty();
        List<List<?>> getMissing();
        List[] getRawArray();
        java.util.Queue<State> getQueue();
        java.util.SortedSet<List<State>> getBadSet();
        java.util.SortedMap<String[], State> getBadMap();
        java.util.SortedSet<String> getValidSet();
    }

    public static void main(String[] args) throws Throwable {
        String[] keys = {"array", "absent", "unknown", "wrong", "nested", "wildcard", "raw", "empty", "missing", "rawArray",
                "queue", "badSet", "badMap", "validSet"};
        ArrayType<?> grid = new ArrayType<>(2, SimpleType.STRING);
        ArrayType<?> strings = new ArrayType<>(1, SimpleType.STRING);
        CompositeType type = new CompositeType("T", "T", keys, keys, new OpenType<?>[]{
                grid, grid, SimpleType.STRING, SimpleType.INTEGER, strings, strings, strings, strings, grid, grid, strings, grid, strings, strings});
        String[] bad = {"READY", "MISSING"};
        CompositeData data = new CompositeDataSupport(type, keys, new Object[]{
                new String[][] {bad}, null, "UNKNOWN", 42, bad, bad, bad, new String[0], null, new String[0][], null, new String[0][], null, null});
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        System.out.println(handler.invoke(null, Object.class.getMethod("getClass"), null)
                == CompositeDataInvocationHandler.class);
        for (String suffix : new String[]{"Array", "Absent", "Unknown", "Wrong", "Nested", "Wildcard", "Raw", "Empty", "Missing", "RawArray",
                "Queue", "BadSet", "BadMap", "ValidSet"}) {
            Method method = View.class.getMethod("get" + suffix);
            try {
                Object value = handler.invoke(null, method, null);
                System.out.println(suffix + "/" + (value == null ? "null" : value.getClass().getName()));
            } catch (InvalidObjectException e) {
                // The raw collection diagnostic lists methods in unspecified reflection order.
                System.out.println(suffix + "/" + e.getClass().getName() +
                        (e.getCause() == null ? "" : "/" + e.getMessage() + "/" + e.getCause().getClass().getName()));
            } catch (ClassCastException | OpenDataException e) {
                System.out.println(suffix + "/" + e.getClass().getName());
            }
        }
    }
}
