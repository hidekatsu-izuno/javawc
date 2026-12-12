public class ParentBridge {
    public static String origin() { return "outer"; }
    public static boolean sees(String name) {
        try {
            Class.forName(name);
            return true;
        } catch (ClassNotFoundException expected) {
            return false;
        }
    }
    public static String linkChild() {
        try {
            return Choice.value();
        } catch (NoClassDefFoundError expected) {
            return "not visible";
        }
    }
    static String packageOnly() { return "shared"; }
}
