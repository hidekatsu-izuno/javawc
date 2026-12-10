import java.io.IOException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.security.AccessControlContext;
import java.security.AccessController;
import java.security.Permission;
import java.security.PrivilegedAction;
import java.security.PrivilegedActionException;
import java.security.PrivilegedExceptionAction;
import java.security.ProtectionDomain;

public final class PrivilegedActionProbe {
    private interface Check {
        Object run() throws Exception;
    }

    private static void show(String name, Check call) {
        try {
            System.out.println(name + "=" + call.run());
        } catch (Throwable result) {
            System.out.println(
                    name + "=" + result.getClass().getSimpleName() + ":" + result.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        PrivilegedAction<String> plain = () -> "plain";
        PrivilegedExceptionAction<String> checked = () -> "checked";
        AccessControlContext context = new AccessControlContext(new ProtectionDomain[0]);
        Permission permission = new RuntimePermission("getClassLoader");
        show("plain", () -> AccessController.doPrivileged(plain));
        show("plain-context", () -> AccessController.doPrivileged(plain, context));
        show("plain-combiner", () -> AccessController.doPrivilegedWithCombiner(plain));
        show("plain-limit", () -> AccessController.doPrivileged(plain, context, permission));
        show("plain-combiner-limit",
                () -> AccessController.doPrivilegedWithCombiner(plain, context, permission));
        show("checked", () -> AccessController.doPrivileged(checked));
        show("checked-context", () -> AccessController.doPrivileged(checked, context));
        show("checked-combiner", () -> AccessController.doPrivilegedWithCombiner(checked));
        show("checked-limit", () -> AccessController.doPrivileged(checked, context, permission));
        show("checked-combiner-limit",
                () -> AccessController.doPrivilegedWithCombiner(checked, context, permission));
        show("null-result",
                () -> AccessController.doPrivileged((PrivilegedExceptionAction<Object>) () -> null));

        IOException failure = new IOException("checked failure");
        PrivilegedExceptionAction<String> failed = () -> { throw failure; };
        show("wrapped", () -> {
            try {
                AccessController.doPrivileged(failed);
                return "missing";
            } catch (PrivilegedActionException wrapper) {
                return (wrapper.getException() == failure) + ":" + (wrapper.getCause() == failure)
                        + ":" + wrapper.getMessage() + ":" + wrapper.toString();
            }
        });
        show("wrapped-combiner", () -> {
            try {
                AccessController.doPrivilegedWithCombiner(failed, context, permission);
                return false;
            } catch (PrivilegedActionException wrapper) {
                return wrapper.getException() == failure;
            }
        });
        RuntimeException unchecked = new IllegalStateException("unchecked");
        show("unchecked", () -> {
            try {
                AccessController.doPrivileged(
                        (PrivilegedExceptionAction<Object>) () -> { throw unchecked; });
                return false;
            } catch (RuntimeException caught) {
                return caught == unchecked;
            }
        });
        show("unchecked-plain", () -> {
            try {
                AccessController.doPrivileged((PrivilegedAction<Object>) () -> { throw unchecked; });
                return false;
            } catch (RuntimeException caught) {
                return caught == unchecked;
            }
        });
        AssertionError error = new AssertionError("error");
        show("error", () -> {
            try {
                AccessController.doPrivileged(
                        (PrivilegedExceptionAction<Object>) () -> { throw error; });
                return false;
            } catch (AssertionError caught) {
                return caught == error;
            }
        });
        show("null-plain", () -> AccessController.doPrivileged((PrivilegedAction<?>) null));
        show("null-checked", () -> AccessController.doPrivileged((PrivilegedExceptionAction<?>) null));
        show("null-combiner",
                () -> AccessController.doPrivilegedWithCombiner((PrivilegedExceptionAction<?>) null));
        show("null-permissions", () -> AccessController.doPrivileged(checked, null, (Permission[]) null));
        show("null-entry", () -> AccessController.doPrivilegedWithCombiner(
                checked, null, new Permission[] { null }));
        show("plain-null-entry", () -> AccessController.doPrivileged(
                plain, null, new Permission[] { permission, null }));
        show("double-null", () -> AccessController.doPrivileged(
                (PrivilegedExceptionAction<?>) null, null, (Permission[]) null));
        show("empty-permissions", () -> AccessController.doPrivileged(checked, null, new Permission[0]));

        show("new-null", () -> {
            PrivilegedActionException exception = new PrivilegedActionException(null);
            return exception.getCause() + ":" + exception.getException() + ":"
                    + exception.getMessage() + ":" + exception;
        });
        show("new-checked", () -> {
            PrivilegedActionException exception = new PrivilegedActionException(failure);
            return exception.getException() == failure && exception.getCause() == failure;
        });
        show("cause-locked", () -> {
            PrivilegedActionException exception = new PrivilegedActionException(null);
            try {
                exception.initCause(failure);
                return false;
            } catch (IllegalStateException caught) {
                return exception.getCause() == null;
            }
        });
        show("method-contract", () -> {
            Method run = PrivilegedExceptionAction.class.getMethod("run");
            Method invoke = AccessController.class.getMethod(
                    "doPrivileged", PrivilegedExceptionAction.class);
            Method limited = AccessController.class.getMethod(
                    "doPrivilegedWithCombiner", PrivilegedExceptionAction.class,
                    AccessControlContext.class, Permission[].class);
            return PrivilegedExceptionAction.class.isInterface() + ":"
                    + run.getExceptionTypes()[0].getName() + ":"
                    + invoke.getExceptionTypes()[0].getName() + ":"
                    + Modifier.isNative(invoke.getModifiers()) + ":" + limited.isVarArgs();
        });
    }
}
