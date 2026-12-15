import javax.management.*;
import javax.management.loading.ClassLoaderRepository;
import javax.management.loading.DefaultLoaderRepository;
import javax.management.loading.PrivateClassLoader;

@SuppressWarnings("deprecation")
public class JmxLoadingProbe {
    static boolean initialized;
    public static class Target {
        static { initialized = true; }
    }

    public static class Loader extends ClassLoader implements DynamicMBean {
        int probes;
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            if (name.equals("missing.Type")) probes++;
            return super.loadClass(name);
        }
        public Object getAttribute(String name) { return null; }
        public AttributeList getAttributes(String[] names) { return new AttributeList(); }
        public void setAttribute(Attribute a) {}
        public AttributeList setAttributes(AttributeList a) { return a; }
        public Object invoke(String name, Object[] args, String[] types) { return null; }
        public MBeanInfo getMBeanInfo() {
            return new MBeanInfo(getClass().getName(), "loader", null, null, null, null);
        }
    }

    public static class Hidden extends Loader implements PrivateClassLoader {}

    static void lookupDefault() throws Exception {
        try { System.out.println(DefaultLoaderRepository.loadClass("java.lang.String") == String.class); }
        catch (ClassNotFoundException e) { System.out.println("no server " + e.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        new DefaultLoaderRepository();
        System.out.println(ClassLoaderRepository.class.getMethod("loadClassBefore", ClassLoader.class, String.class)
                .getExceptionTypes()[0] == ClassNotFoundException.class);
        System.out.println(DefaultLoaderRepository.class.getMethod("loadClass", String.class)
                .getExceptionTypes()[0] == ClassNotFoundException.class);
        System.out.println(MBeanServer.class.getMethod("getClassLoaderFor", ObjectName.class)
                .getExceptionTypes()[0] == InstanceNotFoundException.class);
        Thread current = Thread.currentThread();
        ClassLoader previous = current.getContextClassLoader();
        current.setContextClassLoader(null);
        MBeanServer isolated;
        try { isolated = MBeanServerFactory.newMBeanServer(); }
        finally { current.setContextClassLoader(previous); }
        System.out.println(isolated.getClassLoaderRepository().loadClass("JmxLoadingProbe") == JmxLoadingProbe.class);
        lookupDefault();
        MBeanServer server = MBeanServerFactory.createMBeanServer();
        lookupDefault();
        ClassLoaderRepository repo = server.getClassLoaderRepository();
        System.out.println(repo == MBeanServerFactory.getClassLoaderRepository(server));
        System.out.println(repo != isolated.getClassLoaderRepository());
        String target = "JmxLoadingProbe$Target";
        ClassLoader app = JmxLoadingProbe.class.getClassLoader();
        System.out.println(repo.loadClass(target) == Target.class);
        System.out.println(repo.loadClassBefore(null, target) == Target.class);
        System.out.println(repo.loadClassWithout(app, "java.lang.String") == String.class);
        System.out.println(DefaultLoaderRepository.loadClassWithout(null, target) == Target.class);
        System.out.println(javax.management.DefaultLoaderRepository.loadClass(target) == Target.class);
        System.out.println("initialized " + initialized);
        try { repo.loadClassBefore(app, target); throw new AssertionError(); }
        catch (ClassNotFoundException e) { System.out.println("before " + e.getMessage()); }
        try { repo.loadClassWithout(app, target); throw new AssertionError(); }
        catch (ClassNotFoundException e) { System.out.println("without " + e.getMessage()); }
        Loader first = new Loader(), second = new Loader(), hidden = new Hidden();
        ObjectName a = new ObjectName("test:name=a");
        server.registerMBean(first, a);
        server.registerMBean(hidden, new ObjectName("test:name=hidden"));
        server.registerMBean(second, new ObjectName("test:name=b"));
        System.out.println(server.getClassLoader(a) == first);
        System.out.println(server.getClassLoaderFor(a) == app);
        System.out.println(server.getClassLoader(new ObjectName("test:name=hidden")) == hidden);
        System.out.println(server.getClassLoader(null) == null);
        ObjectName delegate = new ObjectName("JMImplementation:type=MBeanServerDelegate");
        System.out.println(server.getClassLoaderFor(delegate) == null);
        try { server.getClassLoader(delegate); throw new AssertionError(); }
        catch (InstanceNotFoundException expected) { System.out.println(expected.getMessage()); }
        try { repo.loadClassBefore(second, "missing.Type"); }
        catch (ClassNotFoundException e) { System.out.println(first.probes + "/" + hidden.probes + "/" + second.probes); }
        try { repo.loadClassWithout(first, "missing.Type"); }
        catch (ClassNotFoundException e) { System.out.println(first.probes + "/" + hidden.probes + "/" + second.probes); }
        server.unregisterMBean(a);
        try { repo.loadClass("missing.Type"); }
        catch (ClassNotFoundException e) { System.out.println(first.probes + "/" + hidden.probes + "/" + second.probes); }
        MBeanServerFactory.releaseMBeanServer(server);
        lookupDefault();
        System.out.println(repo.loadClass(target) == Target.class);
    }
}
