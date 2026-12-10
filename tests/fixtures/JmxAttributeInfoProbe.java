import java.lang.reflect.Constructor;
import javax.management.Attribute;
import javax.management.AttributeList;
import javax.management.AttributeNotFoundException;
import javax.management.DynamicMBean;
import javax.management.MBeanAttributeInfo;
import javax.management.MBeanFeatureInfo;
import javax.management.MBeanInfo;
import javax.management.MBeanRegistration;
import javax.management.MBeanRegistrationException;
import javax.management.MBeanServer;
import javax.management.ObjectName;
import java.lang.management.ManagementFactory;

public final class JmxAttributeInfoProbe {
    private static void print(MBeanAttributeInfo info) {
        System.out.println(info.getName() + "|" + info.getType() + "|" + info.getDescription()
                + "|" + info.isReadable() + "|" + info.isWritable() + "|" + info.isIs());
    }

    private static void flags(String type, boolean readable) {
        try {
            print(new MBeanAttributeInfo(null, type, null, readable, true, true));
        } catch (IllegalArgumentException | NullPointerException failure) {
            System.out.println(failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    private static final class HiddenAttribute extends MBeanAttributeInfo {
        HiddenAttribute() {
            super("hidden", "int", "override", true, false, false);
        }

        @Override
        public boolean isReadable() {
            return false;
        }
    }

    public static class Bean implements DynamicMBean {
        private final MBeanInfo metadata;

        Bean(MBeanAttributeInfo[] attributes) {
            metadata = new MBeanInfo("FixtureBean", "fixture", attributes, null, null, null);
        }

        public MBeanInfo getMBeanInfo() {
            return metadata;
        }

        public Object getAttribute(String name) throws AttributeNotFoundException {
            if ("ready".equals(name)) {
                return Boolean.TRUE;
            }
            throw new AttributeNotFoundException(name);
        }

        public void setAttribute(Attribute attribute) {}

        public AttributeList getAttributes(String[] attributes) {
            return new AttributeList();
        }

        public AttributeList setAttributes(AttributeList attributes) {
            return new AttributeList();
        }

        public Object invoke(String name, Object[] parameters, String[] signature) {
            return null;
        }
    }

    public static final class Lifecycle extends Bean implements MBeanRegistration {
        Throwable beforeRegister;
        Exception beforeUnregister;

        Lifecycle(Throwable beforeRegister) {
            super(new MBeanAttributeInfo[0]);
            this.beforeRegister = beforeRegister;
        }

        public ObjectName preRegister(MBeanServer server, ObjectName name) throws Exception {
            if (beforeRegister instanceof Error) {
                throw (Error) beforeRegister;
            }
            if (beforeRegister != null) {
                throw (Exception) beforeRegister;
            }
            return name;
        }

        public void postRegister(Boolean succeeded) {}

        public void preDeregister() throws Exception {
            if (beforeUnregister != null) {
                throw beforeUnregister;
            }
        }

        public void postDeregister() {}
    }

    private static void cause(String phase, Exception failure, Throwable original) {
        System.out.println(phase + "|" + failure.getClass().getName() + "|" + failure.getMessage()
                + "|" + (failure.getCause() == original) + "|" + (failure == original));
    }

    public static void main(String[] args) throws Exception {
        for (String type : new String[] { null, "java.lang.Integer", "boolean", "java.lang.Boolean" }) {
            flags(type, false);
            flags(type, true);
        }
        print(new MBeanAttributeInfo(null, null, null, false, false, false));

        Constructor<MBeanAttributeInfo> constructor = MBeanAttributeInfo.class.getConstructor(
                String.class, String.class, String.class, boolean.class, boolean.class, boolean.class);
        MBeanAttributeInfo ready = constructor.newInstance("ready", "boolean", "status", true, false, true);
        print(ready);
        MBeanAttributeInfo write = new MBeanAttributeInfo("write", "int", "write only", false, true, false);
        print(write);
        System.out.println("declarations|" + (MBeanAttributeInfo.class.getMethod("getName").getDeclaringClass()
                == MBeanFeatureInfo.class) + "|" + (MBeanAttributeInfo.class.getMethod("isReadable")
                .getDeclaringClass() == MBeanAttributeInfo.class));

        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName name = new ObjectName("javawc.fixture:type=AttributeInfo");
        server.registerMBean(new Bean(new MBeanAttributeInfo[] { ready, write, new HiddenAttribute() }), name);
        MBeanInfo metadata = server.getMBeanInfo(name);
        MBeanAttributeInfo[] copy = metadata.getAttributes();
        copy[0] = null;
        System.out.println("metadata|" + metadata.getClassName() + "|" + metadata.getDescription()
                + "|" + (metadata.getAttributes()[0] == ready));
        for (MBeanAttributeInfo attribute : metadata.getAttributes()) {
            if (attribute.isReadable()) {
                System.out.println(attribute.getName() + "=" + server.getAttribute(name, attribute.getName()));
            }
        }
        server.unregisterMBean(name);
        System.out.println("registered|" + server.isRegistered(name));

        for (Throwable failure : new Throwable[] {
                new Exception("checked"), new IllegalStateException("runtime"), new AssertionError("error"),
                new MBeanRegistrationException(new Exception("wrapped"), "preserved")
        }) {
            try {
                server.registerMBean(new Lifecycle(failure), name);
            } catch (Exception thrown) {
                cause("before-register", thrown, failure);
            }
        }
        Lifecycle lifecycle = new Lifecycle(null);
        server.registerMBean(lifecycle, name);
        lifecycle.beforeUnregister = new Exception("leave registered");
        try {
            server.unregisterMBean(name);
        } catch (Exception thrown) {
            cause("before-unregister", thrown, lifecycle.beforeUnregister);
        }
        System.out.println("still registered|" + server.isRegistered(name));
        lifecycle.beforeUnregister = null;
        server.unregisterMBean(name);
    }
}
