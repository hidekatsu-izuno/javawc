import javax.management.*;

public class JmxMetadataProbe {
    private static void check(Object first, Object same, Object different) {
        System.out.println(first.equals(first) + ":" + first.equals(same) + ":" +
                same.equals(first) + ":" + first.equals(different) + ":" +
                first.equals(null) + ":" + first.equals("other"));
        System.out.println(first.hashCode() + ":" + same.hashCode() + ":" + different.hashCode());
        if (first.getClass() != MBeanFeatureInfo.class) System.out.println(first);
    }

    private static MBeanInfo bean(int mode) {
        MBeanParameterInfo p = new MBeanParameterInfo("count", "int", "units");
        MBeanAttributeInfo a = new MBeanAttributeInfo("Ready", "boolean", "state", true, false, true);
        MBeanAttributeInfo b = new MBeanAttributeInfo("Value", "int", "value", true, true, false);
        MBeanConstructorInfo c = new MBeanConstructorInfo("Counter", "create", new MBeanParameterInfo[]{p});
        MBeanOperationInfo op = new MBeanOperationInfo("add", "increment", new MBeanParameterInfo[]{p},
                "int", MBeanOperationInfo.ACTION_INFO);
        MBeanNotificationInfo n = new MBeanNotificationInfo(new String[]{"changed", "added"}, "Notice", "event");
        return new MBeanInfo(mode == 2 ? "Other" : "Counter", "counter",
                mode == 1 ? new MBeanAttributeInfo[]{b, a} : new MBeanAttributeInfo[]{a, b},
                new MBeanConstructorInfo[]{c}, new MBeanOperationInfo[]{op}, new MBeanNotificationInfo[]{n},
                new ImmutableDescriptor("unit=items"));
    }

    public static void main(String[] args) {
        MBeanInfo a = bean(0);
        MBeanInfo b = bean(0);
        check(a, b, bean(1));
        System.out.println(a.equals(bean(2)));
        check(new MBeanFeatureInfo("n", "d"), new MBeanFeatureInfo("n", "d"),
                new MBeanFeatureInfo("n", "d", new ImmutableDescriptor("key=value")));
        check(a.getAttributes()[0], b.getAttributes()[0],
                new MBeanAttributeInfo("Ready", "boolean", "state", true, true, true));
        check(a.getConstructors()[0], b.getConstructors()[0],
                new MBeanConstructorInfo("Counter", "create", null));
        check(a.getOperations()[0], b.getOperations()[0],
                new MBeanOperationInfo("add", "increment", a.getOperations()[0].getSignature(),
                        "int", MBeanOperationInfo.INFO));
        check(a.getOperations()[0].getSignature()[0], b.getConstructors()[0].getSignature()[0],
                new MBeanParameterInfo("count", "long", "units"));
        check(a.getNotifications()[0], b.getNotifications()[0],
                new MBeanNotificationInfo(new String[]{"added", "changed"}, "Notice", "event"));
        for (int mode = 0; mode < 4; mode++) {
            System.out.println(new MBeanAttributeInfo("v", "int", "number", (mode & 1) != 0,
                    (mode & 2) != 0, false));
            System.out.println(new MBeanOperationInfo("ping", "status", null, "void", mode));
        }
        check(new MBeanInfo(null, null, null, null, null, null),
                new MBeanInfo(null, null, null, null, null, null), a);
    }
}
