package example.nested;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import org.springframework.stereotype.Component;

@Component
public class Destination {
    public String name() {
        try (var stream = Destination.class.getResourceAsStream("destination.txt")) {
            return new String(stream.readAllBytes(), StandardCharsets.UTF_8).trim();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}

class Unmarked {}
