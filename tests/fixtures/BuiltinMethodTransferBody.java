package builtinmethod;

import java.lang.reflect.Method;
import java.util.AbstractList;

public final class BuiltinMethodTransferBody extends AbstractList<Object>
        implements BuiltinMethodTransferProbe.Access {
    private int removed;

    public int size() {
        return 4;
    }

    public Object get(int index) {
        return "runtime-defined receiver";
    }

    protected void removeRange(int fromIndex, int toIndex) {
        removed += toIndex - fromIndex;
    }

    public int removed() {
        return removed;
    }

    public Object invoke(Method method, Object receiver, Object... arguments) throws Exception {
        return method.invoke(receiver, arguments);
    }

    public String failure(Method method, Object receiver, Object... arguments) throws Exception {
        try {
            method.invoke(receiver, arguments);
            return "accepted";
        } catch (IllegalAccessException failure) {
            return "access";
        } catch (IllegalArgumentException failure) {
            return "argument";
        } catch (NullPointerException failure) {
            return "null";
        }
    }

    public Method minimum() throws Exception {
        return Math.class.getMethod("min", long.class, long.class);
    }

    public Method forName() throws Exception {
        return Class.class.getMethod("forName", String.class);
    }

    public Method removeRangeMethod() throws Exception {
        return AbstractList.class.getDeclaredMethod("removeRange", int.class, int.class);
    }
}
