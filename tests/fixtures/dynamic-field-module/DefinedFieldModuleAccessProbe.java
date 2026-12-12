package fieldaccess.probe;

import fieldaccess.api.AccessBridge;
import java.lang.reflect.Field;
import java.lang.reflect.InaccessibleObjectException;

public final class DefinedFieldModuleAccessProbe {
    public static void main(String[] args) throws Exception {
        Class<?> closed = AccessBridge.define(false);
        Field publicField = closed.getField("value");
        Field secret = closed.getDeclaredField("secret");
        System.out.println("same module:" + AccessBridge.readInside(closed));
        System.out.println("closed:" + publicField.canAccess(null)
                + ":" + publicField.trySetAccessible() + ":" + secret.trySetAccessible());
        try {
            publicField.getInt(null);
            throw new AssertionError("Expected the closed package to reject reflective access");
        } catch (IllegalAccessException denied) {
            System.out.println("closed access denied");
        }
        try {
            secret.setAccessible(true);
            throw new AssertionError("Expected the closed package to reject suppressing access checks");
        } catch (InaccessibleObjectException denied) {
            System.out.println("closed override denied");
        }

        Class<?> open = AccessBridge.define(true);
        Field openField = open.getField("value");
        Field openSecret = open.getDeclaredField("secret");
        System.out.println("open:" + openField.canAccess(null) + ":" + openField.getInt(null)
                + ":" + openSecret.trySetAccessible() + ":" + openSecret.getInt(null));

        Field nested = AccessBridge.protectedNestedField();
        System.out.println("protected nested:" + nested.canAccess(null) + ":"
                + nested.trySetAccessible());
    }
}
