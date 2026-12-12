public class ConstableReleaseProbe {
    public static void main(String[] args) {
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
