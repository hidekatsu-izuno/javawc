import java.lang.reflect.Method;
import javax.management.IntrospectionException;
import javax.management.MBeanAttributeInfo;
import javax.management.MBeanConstructorInfo;
import javax.management.MBeanOperationInfo;
import javax.management.MBeanParameterInfo;

public class JmxReflectionProbe {
    public JmxReflectionProbe() {}
    private JmxReflectionProbe(int n, String[][] names, long[] values) {}
    public static String[][] read(boolean enabled, Object[] items) { return null; }
    public void reset() {}

    public Boolean isReady() { return null; }
    public boolean isActive() { return true; }
    public String isText() { return ""; }
    public int setReady(Boolean value) { return 0; }

    private static void attribute(Method getter, Method setter) {
        try {
            MBeanAttributeInfo a = new MBeanAttributeInfo("name", "desc", getter, setter);
            System.out.println(a.getName() + "/" + a.getDescription() + "/" + a.getType() +
                    "/" + a.isReadable() + "/" + a.isWritable() + "/" + a.isIs());
        } catch (IntrospectionException expected) {
            System.out.println(expected.getMessage());
        }
    }

    private static void signature(MBeanParameterInfo[] parameters) {
        for (MBeanParameterInfo parameter : parameters) {
            MBeanParameterInfo copy = (MBeanParameterInfo) parameter.clone();
            System.out.println((copy != parameter) + "/" + copy.getName() + "/" +
                    copy.getType() + "/" + copy.getDescription());
        }
    }

    public static void main(String[] args) throws Exception {
        Class<JmxReflectionProbe> type = JmxReflectionProbe.class;
        Method get = type.getMethod("isReady");
        Method set = type.getMethod("setReady", Boolean.class);
        attribute(get, set);
        attribute(null, set);
        attribute(type.getMethod("isActive"), null);
        attribute(type.getMethod("isText"), null);
        attribute(null, null);
        attribute(set, null);
        attribute(type.getMethod("reset"), null);
        attribute(null, get);
        attribute(type.getMethod("isActive"), set);
        MBeanConstructorInfo ctor = new MBeanConstructorInfo("build",
                type.getDeclaredConstructor(int.class, String[][].class, long[].class));
        System.out.println(ctor.getName() + "/" + ctor.getDescription());
        signature(ctor.getSignature());
        System.out.println(new MBeanConstructorInfo(null, type.getConstructor()).getSignature().length);
        MBeanOperationInfo op = new MBeanOperationInfo("fetch",
                type.getMethod("read", boolean.class, Object[].class));
        MBeanOperationInfo copy = (MBeanOperationInfo) op.clone();
        copy.getSignature()[0] = null;
        System.out.println((op != copy) + "/" + copy.getName() + "/" + copy.getDescription() +
                "/" + copy.getReturnType() + "/" + copy.getImpact());
        signature(copy.getSignature());
        MBeanOperationInfo reset = new MBeanOperationInfo(null, type.getMethod("reset"));
        System.out.println(reset.getDescription() + "/" + reset.getReturnType() + "/" +
                reset.getSignature().length);
        try {
            new MBeanConstructorInfo("bad", null);
        } catch (NullPointerException expected) {
            System.out.println("null constructor/" + expected.getMessage());
        }
        try {
            new MBeanOperationInfo("bad", null);
        } catch (NullPointerException expected) {
            System.out.println("null method/" + expected.getMessage());
        }
    }
}
