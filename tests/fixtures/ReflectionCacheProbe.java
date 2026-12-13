package reflectlink;

import java.lang.reflect.InvocationTargetException;

// Only the outer class and the loader are on the application class path.
public class ReflectionCacheProbe {
    public static class Late extends Exception {}
    public static class Owner {
        public Owner() throws Late {}
        public static Class<?> literal() { return Late.class; }
    }
    public static class Argument {
        public Argument(Late value) {}
    }

    private static void access(Class<?> owner, boolean literal) throws Exception {
        try {
            if (literal) {
                owner.getMethod("literal").invoke(null);
            } else {
                owner.getConstructor();
            }
            throw new AssertionError("unexpected resolution");
        } catch (InvocationTargetException e) {
            report((NoClassDefFoundError) e.getCause());
        } catch (NoClassDefFoundError e) {
            report(e);
        }
    }

    private static void report(NoClassDefFoundError failure) {
        System.out.println(failure.getMessage() + " " + failure.getCause());
    }

    private static Class<?> exercise(boolean literalFirst) throws Exception {
        ReflectionLinkageLoader loader = new ReflectionLinkageLoader();
        Class<?> owner = loader.define("ReflectionCacheProbe", "Owner");
        access(owner, literalFirst);
        Class<?> late = loader.define("ReflectionCacheProbe", "Late");
        // The same symbolic reference stays failed even though Late now exists.
        access(owner, !literalFirst);
        access(owner, literalFirst);
        return late;
    }

    public static void main(String[] args) throws Exception {
        Class<?> first = exercise(false);
        Class<?> second = exercise(true);
        ReflectionLinkageLoader loader = new ReflectionLinkageLoader();
        Class<?> local = loader.define("ReflectionCacheProbe", "Late");
        Class<?> owner = loader.define("ReflectionCacheProbe", "Owner");
        owner.getConstructor();
        System.out.println(owner.getMethod("literal").invoke(null) == local);
        Class<?> argument = loader.define("ReflectionCacheProbe", "Argument");
        for (Class<?> type : new Class<?>[] {first, second, local}) {
            try {
                System.out.println(argument.getConstructor(type).getParameterTypes()[0] == local);
            } catch (NoSuchMethodException expected) {
                System.out.println("different loader");
            }
        }
    }
}
