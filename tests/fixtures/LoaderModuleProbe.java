import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public class LoaderModuleProbe extends ClassLoader {
    private static final class Missing extends ClassNotFoundException {}
    private int calls;

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        calls++;
        if (name == null) return Object.class;
        switch (name) {
            case "found": return LoaderModuleProbe.class;
            case "missing": throw new Missing();
            case "error": throw new LinkageError("link");
            case "runtime": throw new IllegalArgumentException("bad name");
            default: return super.findClass(name);
        }
    }

    private void lookup(String module, String name) {
        try {
            System.out.println(findClass(module, name));
        } catch (LinkageError | RuntimeException error) {
            System.out.println(error);
        }
        System.out.println("calls " + calls);
    }

    static void describe(String name, Class<?>... params) throws Exception {
        Method method = ClassLoader.class.getDeclaredMethod(name, params);
        System.out.println(Modifier.toString(method.getModifiers()));
        System.out.println(method.getGenericReturnType().getTypeName());
        for (Class<?> exception : method.getExceptionTypes()) System.out.println(exception.getName());
    }

    public static void main(String[] args) throws Exception {
        LoaderModuleProbe loader = new LoaderModuleProbe();
        for (String module : new String[]{"java.base", "", null}) {
            for (String name : new String[]{"found", "missing", "absent", "runtime", "error", null}) {
                loader.lookup(module, name);
            }
        }
        describe("findClass", String.class, String.class);
        describe("findClass", String.class);
        describe("loadClass", String.class, boolean.class);
        describe("findResource", String.class, String.class);
    }
}
