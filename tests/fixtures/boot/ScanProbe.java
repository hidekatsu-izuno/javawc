package example.scan;

import org.springframework.context.annotation.AnnotationConfigApplicationContext;
import org.springframework.stereotype.Component;

public class ScanProbe {
    @Component
    public static class Greeting {
        public String text() { return "hello"; }
    }

    @Component
    public static class Message {
        private final Greeting greeting;
        public Message(Greeting greeting) { this.greeting = greeting; }
        public String text() { return greeting.text() + " scan"; }
    }

    public static class Unmarked {}

    public static void main(String[] args) {
        try (var context = new AnnotationConfigApplicationContext("example.scan")) {
            System.out.println(context.getBean(Message.class).text());
            System.out.println(context.getBeansOfType(Greeting.class).size());
            System.out.println(context.getBeansOfType(Unmarked.class).isEmpty());
        }
    }
}
