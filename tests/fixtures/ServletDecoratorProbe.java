package probe;

import jakarta.annotation.Priority;
import jakarta.decorator.Decorator;
import jakarta.decorator.Delegate;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Stereotype;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

@WebServlet("/*")
public class ServletDecoratorProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Special {}

    public interface Message { String text(); }

    @Dependent public static class Plain implements Message {
        int calls;
        public String text() { return "plain" + ++calls; }
    }

    @ApplicationScoped @Special public static class Shared implements Message {
        int calls;
        public String text() { return "shared" + ++calls; }
    }

    @Dependent public static class Label {
        public String prefix() { return "constructor"; }
    }

    @Decorator @Priority(10) public static class Outer implements Message {
        @Inject @Delegate @Any private Message next;
        int count;
        public String text() { return "field" + ++count + "(" + next.text() + ")"; }
    }

    @Decorator @Priority(20) public static class Inner implements Message {
        private final Message next;
        private final Label label;
        @Inject public Inner(Label label, @Delegate @Special Message next) {
            this.label = label;
            this.next = next;
        }
        public String text() { return label.prefix() + "(" + next.text() + ")"; }
    }

    @Decorator public static class XmlEnabled implements Message {
        private Message next;
        @Inject void set(@Delegate @Any Message next) { this.next = next; }
        public String text() { return "xml(" + next.text() + ")"; }
    }

    @Decorator public static class Disabled implements Message {
        @Inject @Delegate Message next;
        public String text() { return "disabled"; }
    }

    public interface Codec<T> { String kind(); }

    @Dependent public static class Words implements Codec<String> {
        public String kind() { return "words"; }
    }

    @Dependent public static class Numbers implements Codec<Integer> {
        public String kind() { return "numbers"; }
    }

    @Decorator @Priority(30) public static class WordDecorator implements Codec<String> {
        @Inject @Delegate Codec<String> words;
        public String kind() { return "only(" + words.kind() + ")"; }
    }

    @Inject Codec<Integer> numbers;
    @Inject Codec<String> words;
    @Inject Message plain;
    @Inject Provider<Message> fresh;
    @Inject @Special Message shared;
    @Inject @Special Provider<Message> same;

    public String result() {
        boolean metadata = Decorator.class.isAnnotationPresent(Stereotype.class)
            && Decorator.class.getAnnotation(Target.class).value()[0] == ElementType.TYPE
            && Delegate.class.getAnnotation(Retention.class).value() == RetentionPolicy.RUNTIME
            && Delegate.class.getAnnotation(Target.class).value()[1] == ElementType.PARAMETER;
        return metadata + " " + plain.text() + " " + fresh.get().text() + " "
            + shared.text() + " " + same.get().text() + " " + words.kind() + " " + numbers.kind();
    }

    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().print(result());
    }
}
