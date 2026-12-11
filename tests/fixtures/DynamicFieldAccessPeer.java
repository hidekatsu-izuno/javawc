package fieldaccess.parent;

import java.lang.reflect.Field;

public class DynamicFieldAccessPeer {
    public static String read(Class<?> owner, Object value) throws Exception {
        Field field = owner.getDeclaredField("regional");
        boolean allowed = field.canAccess(value);
        try {
            int before = field.getInt(value);
            field.setInt(value, before + 1);
            return allowed + ":" + before + ":" + field.getInt(value);
        } catch (IllegalAccessException denied) {
            return allowed + ":denied";
        }
    }
}
