package fieldaccess.child;

import fieldaccess.parent.DynamicFieldAccessTarget;
import java.lang.reflect.Field;

public class DynamicFieldAccessChild extends DynamicFieldAccessTarget {
    public String readInherited(Field instance, Field shared, Object other) throws Exception {
        if (instance.getType() != int.class || shared.getType() != int.class) {
            throw new AssertionError("Expected a shared primitive class mirror");
        }
        boolean onSelf = instance.canAccess(this);
        boolean onParent = instance.canAccess(other);
        int value = instance.getInt(this);
        instance.setInt(this, value + 2);
        int staticValue = shared.getInt(null);
        shared.setInt(new Object(), staticValue + 3);
        try {
            instance.getInt(other);
            throw new AssertionError("Expected protected access to reject the parent receiver");
        } catch (IllegalAccessException denied) {
            return onSelf + ":" + onParent + ":" + value + ":" + instance.getInt(this)
                    + ":" + shared.canAccess(null) + ":" + staticValue + ":" + shared.getInt(null);
        }
    }
}
