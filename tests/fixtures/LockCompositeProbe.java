import java.lang.management.LockInfo;
import javax.management.openmbean.*;

public class LockCompositeProbe {
    static void decode(String name, OpenType<?> type, Object code) throws Exception {
        String[] keys = {"identityHashCode", "className", "extra"};
        OpenType<?>[] types = {type, SimpleType.STRING, SimpleType.BOOLEAN};
        CompositeType schema = new CompositeType("lock", "lock", keys, keys, types);
        CompositeData data = new CompositeDataSupport(schema, keys, new Object[]{code, name, true});
        try {
            LockInfo lock = LockInfo.from(data);
            System.out.println(lock.getClassName() + "/" + lock.getIdentityHashCode() + "/" + lock);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        } catch (NullPointerException ex) {
            System.out.println(name == null ? ex.getMessage() : "null identity");
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(LockInfo.from(null) == null);
        decode("test.Lock", SimpleType.INTEGER, -19);
        decode("", SimpleType.INTEGER, 0);
        decode(null, SimpleType.INTEGER, 3);
        decode("test.Lock", SimpleType.INTEGER, null);
        decode("test.Lock", SimpleType.LONG, 12L);
    }
}
