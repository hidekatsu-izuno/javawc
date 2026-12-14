public class EnvironmentPresenceProbe {
    private static boolean dynamic(String key) {
        return System.getenv(key) != null;
    }

    public static void main(String[] args) {
        System.out.println(System.getenv("APP_NAME") != null);
        System.out.println(System.getenv("EMPTY_SETTING") == null);
        System.out.println(System.getenv("OPT_MISS") == null);
        System.out.println(System.getenv("JAVAWC_PROPERTY_sample") != null);
        System.out.println(System.getenv("APP_NAME"));
        System.out.println(dynamic(args[0]));
        String value = System.getenv("EMPTY_SETTING");
        System.out.println(value == null ? -1 : value.length());
        try {
            dynamic(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
