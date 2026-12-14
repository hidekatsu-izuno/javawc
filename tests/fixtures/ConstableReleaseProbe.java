public class ConstableReleaseProbe {
    public static void main(String[] args) {
        for (String name : new String[]{"java.lang.invoke.TypeDescriptor",
                "java.lang.invoke.TypeDescriptor$OfField", "java.lang.invoke.TypeDescriptor$OfMethod"}) {
            try {
                Class<?> api = Class.forName(name);
                System.out.println(api.isAssignableFrom(Class.class) + "/"
                        + api.isAssignableFrom(java.lang.invoke.MethodType.class));
            } catch (ClassNotFoundException expected) {
                System.out.println("no " + name);
            }
        }
        try {
            System.out.println(Class.forName("java.lang.constant.ConstantDescs").getName());
        } catch (ClassNotFoundException expected) {
            System.out.println("no descriptor constants");
        }
        try {
            Class<?> constable = Class.forName("java.lang.constant.Constable");
            Class<?> descriptor = Class.forName("java.lang.constant.ConstantDesc");
            for (Object value : new Object[]{"text", true, 'a', (byte)1, (short)2, 3, 4L, 5f, 6d,
                    Thread.State.NEW, String.class, java.lang.invoke.MethodType.methodType(void.class), new Object()}) {
                System.out.println(constable.isInstance(value) + "/" + descriptor.isInstance(value));
            }
        } catch (ClassNotFoundException expected) {
            System.out.println("absent");
        }
    }
}
