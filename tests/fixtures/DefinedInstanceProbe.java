import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Parameter;

public final class DefinedInstanceProbe {
    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] classfile) {
            return defineClass(null, classfile, 0, classfile.length);
        }
    }

    private static byte[] classfile() throws Exception {
        try (InputStream source = DefinedInstanceProbe.class.getResourceAsStream("/instance-module.bin")) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            int count;
            while ((count = source.read(buffer)) != -1) out.write(buffer, 0, count);
            return out.toByteArray();
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile = classfile();
        Class<?> module = new Loader().define(classfile);
        Class<?> other = new Loader().define(classfile);
        Constructor<?> create = module.getConstructor(StringBuilder.class);
        System.out.println("constructor:" + (create.getDeclaringClass() == module)
                + ":" + (create.getParameterTypes()[0] == StringBuilder.class));
        Parameter[] parameters = create.getParameters();
        Parameter[] parametersAgain = create.getParameters();
        System.out.println("parameter:" + (parameters != parametersAgain)
                + ":" + (parameters[0] == parametersAgain[0])
                + ":" + (parameters[0].getDeclaringExecutable() == create)
                + ":" + (parameters[0].getType() == StringBuilder.class)
                + ":" + parameters[0].getName());
        Constructor<?>[] publicConstructors = module.getConstructors();
        Constructor<?>[] declaredConstructors = module.getDeclaredConstructors();
        boolean definingTypes = false;
        for (Constructor<?> constructor : declaredConstructors) {
            if (constructor.getParameterCount() == 2) {
                Class<?>[] types = constructor.getParameterTypes();
                definingTypes = types[0] == int.class && types[1] == module;
            }
        }
        System.out.println("enumerated:" + publicConstructors.length + ":" + declaredConstructors.length
                + ":" + definingTypes + ":" + (declaredConstructors != module.getDeclaredConstructors()));
        for (Constructor<?> constructor : publicConstructors) {
            if (constructor.equals(create)) {
                Object enumerated = constructor.newInstance(new StringBuilder("enumerated"));
                System.out.println("enumerated invocation:" + (enumerated.getClass() == module));
            }
        }
        StringBuilder buffer = new StringBuilder("java");
        Object instance = create.newInstance(buffer);
        Object second = other.getConstructor(StringBuilder.class).newInstance(new StringBuilder("other"));
        System.out.println("identity:" + (instance.getClass() == module)
                + ":" + (second.getClass() == other)
                + ":" + module.isInstance(instance) + ":" + other.isInstance(instance));
        System.gc();
        System.out.println("after collection:" + (instance.getClass() == module)
                + ":" + (second.getClass() == other));

        Method value = module.getMethod("value");
        Method append = module.getMethod("append", String.class);
        System.out.println("mutate:" + (append.invoke(instance, "wc") == instance)
                + ":" + (value.invoke(instance) == buffer) + ":" + buffer);
        System.out.println("inside:" + (module.getMethod("objectClass").invoke(instance) == module));
        Object generated = module.getMethod("create", StringBuilder.class).invoke(null, buffer);
        System.out.println("factory:" + (generated.getClass() == module)
                + ":" + (value.invoke(generated) == buffer));

        try {
            append.invoke(second, "!");
            throw new AssertionError("expected IllegalArgumentException");
        } catch (IllegalArgumentException expected) {
            System.out.println("foreign:" + expected.getClass().getSimpleName());
        }
        try {
            value.invoke(null);
            throw new AssertionError("expected NullPointerException");
        } catch (NullPointerException expected) {
            System.out.println("null receiver:" + expected.getClass().getSimpleName());
        }

        Constructor<?> privateConstructor = module.getDeclaredConstructor();
        try {
            privateConstructor.newInstance();
            throw new AssertionError("expected IllegalAccessException");
        } catch (IllegalAccessException expected) {
            System.out.println("private:" + expected.getClass().getSimpleName());
        }
        privateConstructor.setAccessible(true);
        System.out.println("override:" + value.invoke(privateConstructor.newInstance()));

        RuntimeException failure = new IllegalStateException("constructor failed");
        try {
            module.getConstructor(RuntimeException.class).newInstance(failure);
            throw new AssertionError("expected InvocationTargetException");
        } catch (InvocationTargetException expected) {
            System.out.println("exception:" + (expected.getCause() == failure));
        }
    }
}
