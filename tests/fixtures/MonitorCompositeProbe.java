import java.lang.management.MonitorInfo;
import javax.management.openmbean.*;

public class MonitorCompositeProbe {
    static CompositeData frame(boolean modules, String typeName) throws Exception {
        String[] keys = {"className", "methodName", "fileName", "lineNumber", "nativeMethod",
                         "classLoaderName", "moduleName", "moduleVersion"};
        OpenType<?>[] types = {SimpleType.STRING, SimpleType.STRING, SimpleType.STRING, SimpleType.INTEGER,
                SimpleType.BOOLEAN, SimpleType.STRING, SimpleType.STRING, SimpleType.STRING};
        Object[] values = {"app.Lock", "enter", "Lock.java", 17, true, "loader", "app", "1"};
        int n = modules ? 8 : 5;
        String[] names = new String[n];
        OpenType<?>[] schema = new OpenType<?>[n];
        Object[] data = new Object[n];
        System.arraycopy(keys, 0, names, 0, n);
        System.arraycopy(types, 0, schema, 0, n);
        System.arraycopy(values, 0, data, 0, n);
        CompositeType type = new CompositeType(typeName, "frame", names, names, schema);
        return new CompositeDataSupport(type, names, data);
    }

    static void decode(CompositeData frame, boolean omit, int depth) throws Exception {
        String[] keys = {"identityHashCode", "className", "lockedStackDepth", "lockedStackFrame"};
        OpenType<?>[] types = {SimpleType.INTEGER, SimpleType.STRING, SimpleType.INTEGER, frame.getCompositeType()};
        CompositeType schema = new CompositeType("monitor", "monitor", keys, keys, types);
        Object[] values = {31, "lock", depth, omit ? null : frame};
        try {
            MonitorInfo info = MonitorInfo.from(new CompositeDataSupport(schema, keys, values));
            System.out.println(info + "/" + info.getLockedStackDepth() + "/" + info.getLockedStackFrame());
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(MonitorInfo.from(null) == null);
        CompositeData old = frame(false, "frame");
        decode(old, false, 2);
        decode(old, true, -1);
        decode(old, true, 2);
        decode(old, false, -1);
        decode(frame(true, "java.lang.StackTraceElement"), false, 1);
        decode(frame(true, "alternative"), false, 0);
    }
}
