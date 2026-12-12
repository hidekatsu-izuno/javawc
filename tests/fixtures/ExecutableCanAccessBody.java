package executableaccess;

import java.lang.reflect.AccessibleObject;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

public final class ExecutableCanAccessBody extends ExecutableCanAccessProbe.Target
        implements ExecutableCanAccessProbe.Access {
    public ExecutableCanAccessBody() {}

    public ExecutableCanAccessBody(String value) {}

    public String check(AccessibleObject member, Object receiver) {
        try {
            return Boolean.toString(member.canAccess(receiver));
        } catch (IllegalArgumentException failure) {
            return "argument";
        }
    }

    public String invalidReceiver(AccessibleObject member, Object receiver) {
        try {
            return Boolean.toString(member.canAccess(receiver));
        } catch (IllegalArgumentException failure) {
            return failure.getMessage();
        }
    }

    public Method linkedMethod() throws Exception {
        return ExecutableCanAccessProbe.Target.class.getMethod("instance");
    }

    public Constructor<?> linkedConstructor() throws Exception {
        return ExecutableCanAccessProbe.Target.class.getConstructor();
    }

    public Method ownPrivateMethod() throws Exception {
        return getClass().getDeclaredMethod("own");
    }

    public Constructor<?> ownConstructor(boolean empty) throws Exception {
        if (empty) {
            return getClass().getConstructor();
        }
        Class<?>[] parameters = (Class<?>[]) Array.newInstance(Class.class, 1);
        parameters[0] = String.class;
        return getClass().getConstructor(parameters);
    }

    private void own() {}
}
