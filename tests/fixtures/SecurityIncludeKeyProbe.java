import java.security.Security;

public class SecurityIncludeKeyProbe {
    public static void main(String[] args) {
        for (String name : new String[]{"include", "Include", "include "}) {
            try {
                System.out.println("get=" + Security.getProperty(name));
            } catch (IllegalArgumentException e) {
                System.out.println("get=" + e.getMessage());
            }
            try {
                Security.setProperty(name, "local");
                System.out.println("set=" + Security.getProperty(name));
            } catch (IllegalArgumentException e) {
                System.out.println("set=" + e.getMessage());
            }
        }
        try {
            Security.setProperty("include", null);
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }
}
