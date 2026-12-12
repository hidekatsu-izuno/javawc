import org.springframework.context.support.GenericApplicationContext;
public class ContextProbe {
    public static class Greeting {
        public String message() { return "hello"; }
    }
    public static void main(String[] args) {
        try (var context = new GenericApplicationContext()) {
            context.registerBean(Greeting.class);
            context.refresh();
            System.out.println(context.getBean(Greeting.class).message());
        }
    }
}
