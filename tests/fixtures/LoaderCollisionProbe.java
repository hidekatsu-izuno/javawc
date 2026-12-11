import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Array;

public final class LoaderCollisionProbe {
    public static LoaderCollisionValue archiveField;
    private static int unexpectedlyEntered;
    private static int overrideInitializations;

    public interface ReceiverContract {
        int accept(LoaderCollisionValue value);
    }

    public interface DefaultReceiver extends LoaderConstraintDefaultBase {
        default int accept(LoaderCollisionValue value) {
            return 13;
        }
    }

    public static class Receiver implements ReceiverContract {
        public Receiver() {}

        public Receiver(LoaderCollisionValue value) {
            unexpectedlyEntered++;
        }

        public int accept(LoaderCollisionValue value) {
            return ++unexpectedlyEntered;
        }
    }

    public static int accept(LoaderCollisionValue value) {
        return ++unexpectedlyEntered;
    }

    public static Object receiver() {
        return new Receiver();
    }

    public static void overrideInitialized() {
        overrideInitializations++;
    }

    private static final class Loader extends ClassLoader {
        Loader() {}

        Loader(ClassLoader parent) {
            super(parent);
        }

        boolean hideValue;
        boolean shareValue;

        @Override
        protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            if ((name.equals("LoaderCollisionValue") || name.equals("LoaderConstraintDefaultBase")) && !shareValue) {
                if (hideValue) throw new ClassNotFoundException(name);
                Class<?> loaded = findLoadedClass(name);
                return loaded == null ? findClass(name) : loaded;
            }
            return super.loadClass(name, resolve);
        }

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            try (InputStream input = LoaderCollisionProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (input == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream output = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
                byte[] bytes = output.toByteArray();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    public static int next() {
        return LoaderCollisionValue.next();
    }

    public static Object value() {
        return LoaderCollisionValue.value();
    }

    public static Object array() {
        return new LoaderCollisionValue[] { LoaderCollisionValue.value() };
    }

    public static void main(String[] args) throws Exception {
        System.out.println("archive first:" + next());
        Loader loader = new Loader();
        Class<?> module = loader.loadClass("LoaderCollisionModule");
        System.out.println("counters:" + module.getMethod("counters").invoke(null));
        Object[] values = (Object[]) module.getMethod("values").invoke(null);
        System.out.println("one binary name:" + values[0].getClass().getName() + ":" + values[1].getClass().getName());
        System.out.println("different classes:" + (values[0].getClass() != values[1].getClass()));
        System.out.println("defining loader:" + (values[0].getClass().getClassLoader() == loader));
        System.out.println("archive instance:" + (values[1] == value()));
        System.out.println("array components:" + (values[2].getClass().getComponentType() == values[0].getClass())
                + ":" + (values[3].getClass().getComponentType() == values[1].getClass()));
        System.out.println("archive array mirror:" + (values[3].getClass() == LoaderCollisionValue[].class));
        Object[] matrix = (Object[]) module.getMethod("matrix").invoke(null);
        System.out.println("nested array mirror:" + (matrix[0].getClass() == values[2].getClass())
                + ":" + matrix.length + ":" + ((Object[]) matrix[0]).length);
        Object reflected = Array.newInstance(values[0].getClass(), 1);
        System.out.println("reflective array mirror:" + (reflected.getClass() == values[2].getClass()));
        try {
            ((Object[]) values[2])[0] = values[1];
            throw new AssertionError("expected an array store check");
        } catch (ArrayStoreException expected) {
            System.out.println("array store check:" + (((Object[]) values[2])[0] == values[0]));
        }
        System.out.println("type checks:" + module.getMethod("typeChecks", Object.class, Object.class)
                .invoke(null, values[0], values[1]));
        System.out.println("static constraint:" + module.getMethod("staticMismatch").invoke(null));
        System.out.println("virtual constraint:" + module.getMethod("virtualMismatch").invoke(null));
        System.out.println("interface constraint:" + module.getMethod("interfaceMismatch").invoke(null));
        System.out.println("constructor constraint:" + module.getMethod("constructorMismatch").invoke(null));
        System.out.println("field constraint:" + module.getMethod("fieldMismatch").invoke(null));
        System.out.println("rejected operations had no effects:" + (unexpectedlyEntered == 0 && archiveField == null));
        System.out.println("archive last:" + next());

        Loader late = new Loader();
        late.hideValue = true;
        Class<?> lateModule = late.loadClass("LoaderCollisionModule");
        System.out.println("constraint before type loads:" + lateModule.getMethod("holdConstraint").invoke(null));
        try {
            late.findClass("LoaderCollisionValue");
            throw new AssertionError("expected a loader constraint violation");
        } catch (LinkageError failure) {
            System.out.println("late definition constraint:" + failure.getClass().getName());
        }
        late.shareValue = true;
        System.out.println("delegation after rejection:" + (late.loadClass("LoaderCollisionValue") == LoaderCollisionValue.class));

        Loader middle = new Loader();
        middle.hideValue = true;
        Loader leaf = new Loader(middle);
        leaf.hideValue = true;
        Class<?> leafModule = leaf.findClass("LoaderConstraintCaller");
        System.out.println("transitive constraint:" + leafModule.getMethod("connect").invoke(null));
        try {
            leaf.findClass("LoaderCollisionValue");
            throw new AssertionError("expected a transitive loader constraint violation");
        } catch (LinkageError failure) {
            System.out.println("transitive rejection:" + failure.getClass().getName());
        }
        middle.shareValue = true;
        leaf.shareValue = true;
        System.out.println("transitive delegation:" + (leaf.loadClass("LoaderCollisionValue") == LoaderCollisionValue.class));

        Class<?> override = loader.loadClass("LoaderConstraintOverride");
        System.out.println("incompatible override loaded:" + (override.getClassLoader() == loader));
        reportPreparation(override, "override preparation");
        reportPreparation(override, "repeated override preparation");
        reportPreparation(loader.loadClass("LoaderConstraintInherited"), "inherited interface preparation");
        reportPreparation(loader.loadClass("LoaderConstraintDefaultInherited"), "inherited default preparation");
        try {
            Class.forName("LoaderConstraintOverride", true, loader);
            throw new AssertionError("expected preparation before initialization");
        } catch (LinkageError failure) {
            System.out.println("initialization blocked:" + failure.getClass().getName() + ":" + overrideInitializations);
        }

        Loader preparation = new Loader();
        preparation.hideValue = true;
        Class<?> compatible = preparation.loadClass("LoaderConstraintOverride");
        java.lang.reflect.Constructor<?> constructor = compatible.getConstructor();
        System.out.println("prepared without initializing:" + overrideInitializations);
        try {
            preparation.findClass("LoaderCollisionValue");
            throw new AssertionError("expected a preparation constraint violation");
        } catch (LinkageError failure) {
            System.out.println("definition after preparation:" + failure.getClass().getName());
        }
        preparation.shareValue = true;
        System.out.println("preparation delegation:" + (preparation.loadClass("LoaderCollisionValue") == LoaderCollisionValue.class));
        Receiver instance = (Receiver) constructor.newInstance();
        System.out.println("initialized compatible override:" + instance.accept(null) + ":" + overrideInitializations);
    }

    private static void reportPreparation(Class<?> type, String phase) throws Exception {
        try {
            type.getConstructor();
            throw new AssertionError("expected a loader constraint violation preparing " + type.getName());
        } catch (LinkageError failure) {
            System.out.println(phase + ":" + failure.getClass().getName());
        }
    }
}
