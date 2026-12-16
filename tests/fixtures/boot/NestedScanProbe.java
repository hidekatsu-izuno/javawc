package example.nested;

import org.springframework.context.annotation.AnnotationConfigApplicationContext;
import org.springframework.stereotype.Component;

public class NestedScanProbe {
    public interface Greeting {
        String text();
    }

    @Component
    public static class Message {
        private final Greeting greeting;

        public Message(Greeting greeting) {
            this.greeting = greeting;
        }

        public String text() {
            return greeting.text() + " from application";
        }
    }

    public static void main(String[] args) {
        try (var context = new AnnotationConfigApplicationContext("example.nested")) {
            System.out.println(context.getBean(Message.class).text());
            System.out.println(context.getBeansOfType(Greeting.class).size());
            System.out.println(context.containsBean("destination"));
            System.out.println(context.containsBean("unmarked"));
        }
    }
}
