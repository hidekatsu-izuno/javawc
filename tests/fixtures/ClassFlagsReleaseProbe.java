public class ClassFlagsReleaseProbe {
    public static void main(String[] args) {
        try {
            System.out.println(Class.class.getMethod("accessFlags").getName());
        } catch (NoSuchMethodException expected) {
            System.out.println("absent");
        }
    }
}
