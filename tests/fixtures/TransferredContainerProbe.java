import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.util.List;
import java.util.Map;

public class TransferredContainerProbe {
    public interface Factory {
        Map<String, List<String>> create();
    }

    public static void main(String[] args) throws Exception {
        Class<?> body;
        try (InputStream input = TransferredContainerProbe.class.getResourceAsStream("/container.bin")) {
            body = MethodHandles.lookup().defineClass(input.readAllBytes());
        }
        Factory factory = (Factory) body.getConstructor().newInstance();
        for (int i = 0; i < 2; i++) {
            Map<String, List<String>> container = factory.create();
            Object value = container.get("key");
            System.out.println((value instanceof List) + "/" + (value.getClass() == Object.class)
                    + "/" + container.get("key").get(0));
        }
    }
}

class ContainerFactory implements TransferredContainerProbe.Factory {
    public ContainerFactory() {}

    public Map<String, List<String>> create() {
        return Map.of("key", List.of("value"));
    }
}
