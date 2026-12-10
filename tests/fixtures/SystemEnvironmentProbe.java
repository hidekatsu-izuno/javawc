import java.util.Map;
import java.util.TreeMap;

public class SystemEnvironmentProbe {
    private static String failure(Runnable test) {
        try {
            test.run();
            return "returned";
        } catch (RuntimeException error) {
            return error.getClass().getSimpleName();
        }
    }

    public static void main(String[] args) {
        Map<String, String> environment = System.getenv();
        System.out.println("identity|" + (environment == System.getenv()));
        System.out.println("entries|" + new TreeMap<String, String>(environment));
        System.out.println("lookup|" + environment.get("EXAMPLE_A") + "|" + System.getenv("EXAMPLE_A")
                + "|" + environment.getOrDefault("ABSENT", "fallback"));
        System.out.println("keys|" + environment.containsKey("EXAMPLE_B") + "|"
                + environment.containsKey("ABSENT") + "|" + environment.containsValue("two words"));
        System.out.println("hidden|" + environment.containsKey("JAVAWC_PROPERTY_sample")
                + "|" + System.getenv("JAVAWC_RUNTIME_INPUT_ARGUMENTS")
                + "|" + environment.containsKey("JAVAWC_ASSERTION_OPTIONS"));

        System.out.println("types|" + failure(() -> environment.get(null)) + "|"
                + failure(() -> environment.containsKey(Integer.valueOf(1))) + "|"
                + failure(() -> environment.containsValue(null)) + "|"
                + failure(() -> environment.getOrDefault(null, "fallback")));
        System.out.println("immutable|" + failure(() -> environment.put("NEW", "value")) + "|"
                + failure(() -> environment.entrySet().iterator().next().setValue("changed")) + "|"
                + failure(() -> environment.keySet().remove("EXAMPLE_A")));
    }
}
