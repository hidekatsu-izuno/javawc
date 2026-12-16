package example.nested;

import org.springframework.stereotype.Component;

@Component
public class LibraryGreeting implements NestedScanProbe.Greeting {
    private final Destination destination;

    public LibraryGreeting(Destination destination) {
        this.destination = destination;
    }

    public String text() {
        return "hello " + destination.name();
    }
}
