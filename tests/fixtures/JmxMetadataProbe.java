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

    public enum Scale {
        SHORT, LONG;
        public String toString() { return "custom"; }
    }

    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)
    public @interface Units {
        @DescriptorKey("units") String value();
        @DescriptorKey("kind") Class<?> kind() default Integer.class;
        @DescriptorKey("types") Class<?>[] types() default {int.class, String[].class};
        @DescriptorKey("scales") Scale[] scales() default {Scale.LONG, Scale.SHORT};
        @DescriptorKey("empty") Scale[] empty() default {};
    }

    public @interface Nested {}

    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)
    public @interface Single {
        @DescriptorKey("nested") Nested value();
    }

    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)
    public @interface Multiple {
        @DescriptorKey("nested") Nested[] value();
    }

    @Single(@Nested) public void single() {}
    @Multiple({@Nested}) public void multiple() {}
    @Multiple({}) public void empty() {}

    @Units("ms") public JmxMetadataProbe() {}
    public JmxMetadataProbe(@Units("bytes") long size, String label) {}
    @Units("operation") public void measure(@Units("seconds") int time, String label,
                                            @Units("items") long count) {}
    @Units("ms") public int getTime() { return 0; }
    @Units("ms") public void setTime(int time) {}
    @Units("seconds") public void setSeconds(int time) {}

    private static void fields(MBeanFeatureInfo feature) {
        Descriptor d = feature.getDescriptor();
        System.out.println(d.getFieldValue("UNITS") + "/" + d.getFieldValue("kind"));
        String[] types = (String[]) d.getFieldValue("types");
        String[] scales = (String[]) d.getFieldValue("scales");
        System.out.println(types[0] + "/" + types[1] + "/" + scales[0] + "/" + scales[1]
                + "/" + ((String[]) d.getFieldValue("empty")).length);
    }

    public static void main(String[] args) throws Exception {
        class Captured {
            public Captured(@Units("ms") int time) { System.out.println(args.length); }
        }
        try {
            new MBeanConstructorInfo("", Captured.class.getDeclaredConstructors()[0]);
            System.out.println("complete parameter rows");
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("missing parameter row");
        }
        Class<JmxMetadataProbe> type = JmxMetadataProbe.class;
        for (String name : new String[]{"single", "multiple"}) {
            try {
                new MBeanOperationInfo("", type.getMethod(name));
                throw new AssertionError("nested descriptor accepted");
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
        Descriptor empty = new MBeanOperationInfo("", type.getMethod("empty")).getDescriptor();
        System.out.println(((String[]) empty.getFieldValue("nested")).length);
        java.lang.reflect.Method get = type.getMethod("getTime");
        MBeanParameterInfo[] ctor = new MBeanConstructorInfo("",
                type.getConstructor(long.class, String.class)).getSignature();
        fields(ctor[0]);
        System.out.println(ctor[1].getDescriptor().getFieldNames().length);
        MBeanOperationInfo op = new MBeanOperationInfo("",
                type.getMethod("measure", int.class, String.class, long.class));
        fields(op);
        MBeanParameterInfo[] params = op.getSignature();
        fields(params[0]);
        System.out.println(params[1].getDescriptor().getFieldNames().length);
        fields(params[2]);
        fields(new MBeanConstructorInfo("", type.getConstructor()));
        fields(new MBeanOperationInfo("", get));
        fields(new MBeanAttributeInfo("Time", "", get, type.getMethod("setTime", int.class)));
        try {
            new MBeanAttributeInfo("Time", "", get, type.getMethod("setSeconds", int.class));
            throw new AssertionError("conflicting descriptors accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("conflict");
        }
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
