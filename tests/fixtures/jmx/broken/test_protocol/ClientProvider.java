package broken.test_protocol;

public class ClientProvider extends mock.test_protocol.ClientProvider {
    public ClientProvider() {
        throw new IllegalStateException("provider constructor");
    }
}
