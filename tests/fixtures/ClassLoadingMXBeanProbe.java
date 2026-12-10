import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.management.ClassLoadingMXBean;
import java.lang.management.ManagementFactory;
import java.lang.ref.WeakReference;

public final class ClassLoadingMXBeanProbe {
    private static final String BINARY_NAME = "ClassLoadingPayload";

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] classBytes) {
            return defineClass(BINARY_NAME, classBytes, 0, classBytes.length);
        }
    }

    private static byte[] readClass() throws Exception {
        try (InputStream stream = ClassLoadingMXBeanProbe.class.getResourceAsStream("/" + BINARY_NAME + ".class")) {
            if (stream == null) {
                throw new AssertionError("Missing class bytes");
            }
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[1024];
            for (int count; (count = stream.read(buffer)) != -1;) {
                output.write(buffer, 0, count);
            }
            return output.toByteArray();
        }
    }

    private static long total(ClassLoadingMXBean bean) {
        return bean.getTotalLoadedClassCount();
    }

    private static WeakReference<Class<?>> defineDisposable(byte[] classBytes) {
        return new WeakReference<>(new Loader().define(classBytes));
    }

    private static void unload(ClassLoadingMXBean bean) throws Exception {
        long before = bean.getUnloadedClassCount();
        long cumulative = total(bean);
        WeakReference<Class<?>> disposable = defineDisposable(readClass());
        for (int attempt = 0; attempt < 8; attempt++) {
            System.gc();
            if (disposable.get() == null) {
                break;
            }
            Thread.sleep(5);
        }
        System.out.println("probe|unload|" + (disposable.get() == null) + "|"
                + (bean.getUnloadedClassCount() > before) + "|" + (total(bean) > cumulative));
    }

    public static void main(String[] args) throws Exception {
        ClassLoadingMXBean bean = ManagementFactory.getClassLoadingMXBean();
        if (args.length != 0) {
            unload(bean);
            return;
        }
        System.out.println("probe|bean|" + (bean == ManagementFactory.getClassLoadingMXBean()) + "|"
                + bean.getObjectName().getCanonicalName() + "|" + bean.isVerbose());
        System.out.println("probe|signature|" + ClassLoadingMXBean.class.getMethod("getLoadedClassCount")
                .getReturnType().getName() + "|" + (bean.getLoadedClassCount() > 0));
        byte[] classBytes = readClass();
        Loader firstLoader = new Loader();
        Loader secondLoader = new Loader();
        long before = total(bean);
        long unloaded = bean.getUnloadedClassCount();
        Class<?> first = firstLoader.define(classBytes);
        long firstCount = total(bean);
        bean.setVerbose(true);
        boolean verbose = bean.isVerbose();
        Class<?> second = secondLoader.define(classBytes);
        bean.setVerbose(false);
        long secondCount = total(bean);
        System.out.println("probe|definitions|" + first.getName() + "|" + second.getName()
                + "|" + (first.getClassLoader() == firstLoader) + "|" + (second.getClassLoader() == secondLoader)
                + "|" + (first != second) + "|" + (firstCount > before) + "|" + (secondCount > firstCount));
        System.out.println("probe|verbose|" + verbose + "|" + bean.isVerbose());
        try {
            firstLoader.define(classBytes);
            throw new AssertionError("Duplicate class definition succeeded");
        } catch (LinkageError expected) {
            System.out.println("probe|duplicate|" + expected.getClass().getName()
                    + "|" + (bean.getUnloadedClassCount() >= unloaded));
        }
        int loaded = bean.getLoadedClassCount();
        long cumulative = total(bean);
        System.out.println("probe|totals|" + (cumulative >= loaded) + "|"
                + (cumulative >= loaded + bean.getUnloadedClassCount()));
    }
}

class ClassLoadingPayload {}
