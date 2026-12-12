package builtinmethod;

import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.AbstractList;
import java.util.ArrayList;
import java.util.List;

public final class BuiltinMethodTransferProbe {
    public interface Access {
        Object invoke(Method method, Object receiver, Object... arguments) throws Exception;
        String failure(Method method, Object receiver, Object... arguments) throws Exception;
        Method minimum() throws Exception;
        Method forName() throws Exception;
        Method removeRangeMethod() throws Exception;
        int removed();
    }

    public static final class TaggedFailure extends RuntimeException {
        public TaggedFailure(String message) {
            super(message);
        }
    }

    private static final class LocalList extends AbstractList<Object> {
        public int size() {
            return 7;
        }

        public Object get(int index) {
            throw new TaggedFailure("application receiver");
        }
    }

    private static final class Loader extends ClassLoader {
        Access loadBody() throws Exception {
            try (InputStream input = BuiltinMethodTransferProbe.class.getResourceAsStream("/builtin-method-body.bin")) {
                byte[] bytes = input.readAllBytes();
                return (Access) defineClass(null, bytes, 0, bytes.length).getConstructor().newInstance();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Access remote = new Loader().loadBody();
        Method max = Math.class.getMethod("max", long.class, long.class);
        Method substring = String.class.getMethod("substring", int.class, int.class);
        Method size = List.class.getMethod("size");
        Method get = AbstractList.class.getMethod("get", int.class);
        Method remove = AbstractList.class.getDeclaredMethod("removeRange", int.class, int.class);
        Method forName = Class.class.getMethod("forName", String.class);
        Method invoke = Method.class.getMethod("invoke", Object.class, Object[].class);
        LocalList local = new LocalList();
        System.out.println("static " + remote.invoke(max, new Object(), (byte) 4, 17)
                + "/" + remote.minimum().invoke(null, 16, (short) 3));
        System.out.println("receiver " + remote.invoke(substring, "archive", (byte) 1, 4)
                + "/" + remote.failure(substring, null, 0, 1)
                + "/" + remote.failure(substring, new Object(), 0, 1)
                + "/" + remote.failure(substring, "archive", 1)
                + "/" + remote.failure(substring, "archive", 1.0, 4));
        System.out.println("dispatch " + remote.invoke(size, List.of("one"))
                + "/" + remote.invoke(size, local) + "/" + remote.invoke(size, remote)
                + "/" + remote.invoke(get, remote, 0));
        try {
            remote.invoke(get, local, 0);
            throw new AssertionError("Expected the receiver to throw");
        } catch (InvocationTargetException failure) {
            Throwable cause = failure.getCause();
            System.out.println("target " + (cause instanceof TaggedFailure) + "/" + cause.getMessage());
        }
        Object nothing = remote.invoke(remove, remote, 0, 2);
        System.out.println("protected " + (nothing == null) + "/" + remote.removed()
                + "/" + remote.failure(remove, new ArrayList<>(), 0, 0));
        Method fromRemote = remote.removeRangeMethod();
        boolean opened = fromRemote.trySetAccessible();
        if (opened) {
            fromRemote.invoke(remote, 0, 1);
        }
        System.out.println("override " + opened + "/" + fromRemote.canAccess(remote) + "/" + remote.removed());

        Class<?> body = remote.getClass();
        Object found = remote.invoke(forName, null, body.getName());
        System.out.println("loader " + (found == body) + "/"
                + (remote.forName().invoke(null, BuiltinMethodTransferProbe.class.getName())
                        == BuiltinMethodTransferProbe.class));
        try {
            remote.forName().invoke(null, body.getName());
            throw new AssertionError("Expected the application loader to miss the body");
        } catch (InvocationTargetException failure) {
            System.out.println("application loader " + failure.getCause().getClass().getSimpleName());
        }
        System.out.println("indirect " + remote.invoke(invoke, max, null, new Object[] {9, 13L}));
    }
}
