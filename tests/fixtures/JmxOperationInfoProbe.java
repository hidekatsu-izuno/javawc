import java.lang.management.ManagementFactory;
import java.lang.reflect.Constructor;
import javax.management.Attribute;
import javax.management.AttributeList;
import javax.management.DynamicMBean;
import javax.management.MBeanFeatureInfo;
import javax.management.MBeanInfo;
import javax.management.MBeanOperationInfo;
import javax.management.MBeanParameterInfo;
import javax.management.MBeanServer;
import javax.management.ObjectName;

public final class JmxOperationInfoProbe {
    private static final class DerivedParameter extends MBeanParameterInfo {
        DerivedParameter() {
            super("derived", "java.lang.String", "subclass");
        }
    }

    public static final class Bean implements DynamicMBean {
        private final MBeanInfo metadata;

        Bean(MBeanOperationInfo operation) {
            metadata = new MBeanInfo("FixtureBean", "fixture", null, null,
                    new MBeanOperationInfo[] { operation }, null);
        }

        public MBeanInfo getMBeanInfo() {
            return metadata;
        }

        public Object getAttribute(String name) {
            return null;
        }

        public void setAttribute(Attribute attribute) {}

        public AttributeList getAttributes(String[] attributes) {
            return new AttributeList();
        }

        public AttributeList setAttributes(AttributeList attributes) {
            return new AttributeList();
        }

        public Object invoke(String name, Object[] arguments, String[] signature) {
            return name + ":" + signature[0] + "=" + arguments[0];
        }
    }

    private static void impact(int impact) {
        try {
            MBeanOperationInfo operation = new MBeanOperationInfo(null, null, null, null, impact);
            System.out.println("impact|" + operation.getImpact() + "|" + operation.getName()
                    + "|" + operation.getDescription() + "|" + operation.getReturnType());
        } catch (IllegalArgumentException failure) {
            System.out.println("impact|" + failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        Constructor<MBeanParameterInfo> parameterConstructor = MBeanParameterInfo.class.getConstructor(
                String.class, String.class, String.class);
        MBeanParameterInfo parameter = parameterConstructor.newInstance("count", "int", "item count");
        System.out.println("parameter|" + parameter.getName() + "|" + parameter.getType()
                + "|" + parameter.getDescription());
        MBeanParameterInfo emptyParameter = new MBeanParameterInfo(null, null, null);
        System.out.println("parameter|" + emptyParameter.getName() + "|" + emptyParameter.getType()
                + "|" + emptyParameter.getDescription());

        for (String constant : new String[] { "INFO", "ACTION", "ACTION_INFO", "UNKNOWN" }) {
            System.out.println(constant + "|" + MBeanOperationInfo.class.getField(constant).getInt(null));
        }
        for (int value : new int[] { Integer.MIN_VALUE, -1, 0, 1, 2, 3, 4, Integer.MAX_VALUE }) {
            impact(value);
        }

        Constructor<MBeanOperationInfo> operationConstructor = MBeanOperationInfo.class.getConstructor(
                String.class, String.class, MBeanParameterInfo[].class, String.class, int.class);
        MBeanParameterInfo[] input = { parameter, null };
        MBeanOperationInfo operation = operationConstructor.newInstance(
                "items", "return the item count", input, "int", MBeanOperationInfo.INFO);
        System.out.println("operation|" + operation.getName() + "|" + operation.getDescription()
                + "|" + operation.getReturnType() + "|" + operation.getImpact());
        input[0] = null;
        MBeanParameterInfo[] first = operation.getSignature();
        MBeanParameterInfo[] second = operation.getSignature();
        System.out.println("copies|" + (first != input) + "|" + (first != second) + "|"
                + (first[0] == parameter) + "|" + (first[1] == null));
        first[0] = null;
        System.out.println("signature|" + second.length + "|" + (operation.getSignature()[0] == parameter));

        DerivedParameter derived = new DerivedParameter();
        MBeanParameterInfo[] covariant = new MBeanOperationInfo("derived", "", new DerivedParameter[] { derived },
                "void", MBeanOperationInfo.ACTION).getSignature();
        System.out.println("covariant|" + (covariant.getClass() == DerivedParameter[].class)
                + "|" + (covariant[0] == derived));
        DerivedParameter[] typedEmpty = new DerivedParameter[0];
        MBeanParameterInfo[] empty = new MBeanOperationInfo("empty", "", typedEmpty, "void", 0).getSignature();
        MBeanParameterInfo[] absent = new MBeanOperationInfo("absent", "", null, "void", 0).getSignature();
        System.out.println("empty|" + (empty == absent) + "|" + (empty == typedEmpty)
                + "|" + (empty.getClass() == MBeanParameterInfo[].class) + "|" + empty.length);
        System.out.println("declarations|" + (MBeanOperationInfo.class.getMethod("getSignature").getReturnType()
                == MBeanParameterInfo[].class) + "|" + (MBeanParameterInfo.class.getMethod("getDescription")
                .getDeclaringClass() == MBeanFeatureInfo.class));

        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName name = new ObjectName("javawc.fixture:type=OperationInfo");
        server.registerMBean(new Bean(operation), name);
        MBeanOperationInfo[] operations = server.getMBeanInfo(name).getOperations();
        MBeanParameterInfo throughServer = operations[0].getSignature()[0];
        System.out.println("registered|" + (operations[0] == operation) + "|" + (throughServer == parameter));
        System.out.println(server.invoke(name, operation.getName(), new Object[] { 7 },
                new String[] { throughServer.getType() }));
        server.unregisterMBean(name);
    }
}
