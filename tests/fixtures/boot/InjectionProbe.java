import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.context.annotation.AnnotationConfigApplicationContext;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.stereotype.Component;

public class InjectionProbe {
    @Configuration(proxyBeanMethods = false)
    public static class Settings {
        @Bean public String greeting() { return "hello"; }
        @Bean public String destination() { return "spring"; }
    }

    @Component
    public static class Message {
        private final String prefix;
        @Autowired @Qualifier("destination") private String name;

        public Message(@Qualifier("greeting") String prefix) {
            this.prefix = prefix;
        }

        public String text() { return prefix + " " + name; }
    }

    public static void main(String[] args) {
        try (var context = new AnnotationConfigApplicationContext(Settings.class, Message.class)) {
            Message message = context.getBean(Message.class);
            System.out.println(message.text());
            System.out.println(context.getBean(Message.class) == message);
        }
    }
}
