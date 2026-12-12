import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class MemberClassLinkageErrorProbe {
    public static final class ApplicationLinkageError extends LinkageError {
        public ApplicationLinkageError(String message) { super(message); }
    }

    public static final class ApplicationCause extends Exception {
        public ApplicationCause(String message) { super(message); }
    }

    private static final class Loader extends ClassLoader {
        private final Throwable problem;
        int attempts;

        Loader(Throwable problem) { this.problem = problem; }

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals("MemberClassLinkageBody$Member") && ++attempts == 1) {
                if (problem instanceof Error) throw (Error) problem;
                if (problem instanceof RuntimeException) throw (RuntimeException) problem;
                if (problem instanceof ClassNotFoundException) throw (ClassNotFoundException) problem;
            }
            try (InputStream input = MemberClassLinkageErrorProbe.class
                    .getResourceAsStream("/" + name + ".bin")) {
                if (input == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                for (int count; (count = input.read(buffer)) != -1;) {
                    bytes.write(buffer, 0, count);
                }
                byte[] body = bytes.toByteArray();
                return defineClass(name, body, 0, body.length);
            } catch (IOException e) {
                throw new ClassNotFoundException(name, e);
            }
        }
    }

    private static Throwable failure(Class<?> owner, boolean inherited) {
        try {
            if (inherited) owner.getClasses();
            else owner.getDeclaredClasses();
        } catch (LinkageError | IllegalStateException failure) {
            return failure;
        }
        throw new AssertionError("expected class resolution to fail");
    }

    private static String describe(Throwable failure) {
        StringBuilder value = new StringBuilder();
        for (Throwable current = failure; current != null; current = current.getCause()) {
            if (value.length() != 0) value.append(" <- ");
            value.append(current.getClass().getName()).append('(').append(current.getMessage())
                    .append(',').append(current.getSuppressed().length).append(')');
        }
        return value.toString();
    }

    private static boolean canSetCause(Throwable error) {
        try {
            error.initCause(new Exception("new cause"));
            return true;
        } catch (IllegalStateException expected) {
            return false;
        }
    }

    private static void replay(Throwable original, boolean changeCause) throws Exception {
        Loader loader = new Loader(original);
        Class<?> owner = loader.loadClass("MemberClassLinkageBody");
        Throwable first = failure(owner, false);
        System.out.println("first:" + (first == original) + ":" + describe(first));
        first.addSuppressed(new Exception("after first throw"));
        if (changeCause) first.initCause(new Exception("late cause"));
        Throwable second = failure(owner, true);
        Throwable third = failure(owner, false);
        System.out.println("second:" + describe(second));
        System.out.println("third:" + describe(third));
        System.out.println("fresh:" + (first != second) + ":" + (second != third)
                + ":" + (second.getCause() != null && second.getCause() != third.getCause())
                + ":" + canSetCause(second) + ":" + loader.attempts);
    }

    private static Method literalMethod(Class<?> owner, String name) throws Exception {
        Method method = owner.getDeclaredMethod(name);
        method.setAccessible(true);
        return method;
    }

    private static Throwable literalFailure(Method literal) throws Exception {
        try {
            literal.invoke(null);
        } catch (InvocationTargetException expected) {
            return expected.getCause();
        }
        throw new AssertionError("expected class literal resolution to fail");
    }

    private static void sameConstant(boolean literalFirst) throws Exception {
        ClassFormatError original = new ClassFormatError("shared constant");
        Loader loader = new Loader(original);
        Class<?> owner = loader.loadClass("MemberClassLinkageBody");
        Method literal = literalMethod(owner, "literal");
        System.out.println("before:" + loader.attempts);
        Throwable first = literalFirst ? literalFailure(literal) : failure(owner, false);
        Throwable second = literalFirst ? failure(owner, true) : literalFailure(literal);
        System.out.println("shared:" + literalFirst + ":" + (first == original)
                + ":" + (second != first) + ":" + describe(second) + ":" + loader.attempts);
    }

    private static void arrayConstant() throws Exception {
        Loader loader = new Loader(new ClassNotFoundException("delayed element"));
        Class<?> owner = loader.loadClass("MemberClassLinkageBody");
        Method array = literalMethod(owner, "arrayLiteral");
        Throwable first = literalFailure(array);
        Class<?> leaf = (Class<?>) literalMethod(owner, "literal").invoke(null);
        Throwable second = literalFailure(array);
        System.out.println("missing-array:" + describe(first) + ":" + describe(second)
                + ":" + (first != second) + ":" + leaf.getName() + ":" + loader.attempts);
    }

    private static void resolvedConstant() throws Exception {
        Loader loader = new Loader(null);
        Class<?> owner = loader.loadClass("MemberClassLinkageBody");
        Method literal = literalMethod(owner, "literal");
        Class<?> leaf = (Class<?>) literal.invoke(null);
        Class<?> array = (Class<?>) literalMethod(owner, "arrayLiteral").invoke(null);
        System.out.println("resolved:" + (leaf == owner.getDeclaredClasses()[0])
                + ":" + (leaf == literal.invoke(null))
                + ":" + (leaf == array.getComponentType().getComponentType())
                + ":" + loader.attempts);
    }

    public static void main(String[] args) throws Exception {
        VerifyError malformed = new VerifyError("verification error");
        IllegalArgumentException cause = new IllegalArgumentException("bad input");
        cause.initCause(new Exception("inner cause"));
        cause.addSuppressed(new Exception("ignored when replayed"));
        malformed.initCause(cause);
        replay(malformed, false);
        replay(new ClassFormatError(), true);
        ApplicationLinkageError local = new ApplicationLinkageError("application error");
        local.initCause(new IllegalArgumentException("standard cause"));
        replay(local, false);
        UnsupportedClassVersionError version = new UnsupportedClassVersionError("version");
        version.initCause(new ApplicationCause("application cause"));
        replay(version, false);
        VerifyError missingConstructor = new VerifyError("standard error");
        missingConstructor.initCause(new java.awt.AWTError(null));
        replay(missingConstructor, false);
        VerifyError platformCause = new VerifyError("platform cause");
        platformCause.initCause(new java.sql.SQLException("database"));
        replay(platformCause, false);

        IllegalStateException transientFailure = new IllegalStateException("transient");
        Loader loader = new Loader(transientFailure);
        Class<?> owner = loader.loadClass("MemberClassLinkageBody");
        System.out.println("retry:" + (failure(owner, false) == transientFailure)
                + ":" + owner.getDeclaredClasses()[0].getName() + ":" + loader.attempts);
        sameConstant(false);
        sameConstant(true);
        arrayConstant();
        resolvedConstant();
    }
}

class MemberClassLinkageBody {
    public static class Member {}

    public static Class<?> literal() { return Member.class; }

    public static Class<?> arrayLiteral() { return Member[][].class; }
}
