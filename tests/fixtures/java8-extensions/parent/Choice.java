package sample;
public class Choice {
    public static boolean seesChild() {
        try {
            Class.forName("ExtensionProbe");
            return true;
        } catch (ClassNotFoundException expected) {
            return false;
        }
    }
    public static String source() { return "parent"; }
}
