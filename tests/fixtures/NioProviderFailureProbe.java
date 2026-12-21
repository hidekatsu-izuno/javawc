import java.nio.channels.spi.AsynchronousChannelProvider;
import java.nio.channels.spi.SelectorProvider;
import java.util.ServiceConfigurationError;

public class NioProviderFailureProbe {
    public static class NoDefault extends NioProviderDiscoveryProbe.Installed {
        public NoDefault(int unused) {}
    }
    public static void main(String[] args) {
        System.setProperty("java.nio.channels.spi.SelectorProvider", NoDefault.class.getName());
        try {
            SelectorProvider.provider();
            throw new AssertionError("provider accepted without a public no-arg constructor");
        } catch (ServiceConfigurationError expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        // Earlier JDKs retry after a failed property lookup. Holder-based
        // implementations remember the initialization failure instead.
        System.setProperty("java.nio.channels.spi.SelectorProvider",
                NioProviderDiscoveryProbe.Installed.class.getName());
        try {
            System.out.println(SelectorProvider.provider() instanceof NioProviderDiscoveryProbe.Installed);
        } catch (NoClassDefFoundError expected) {
            System.out.println("selector initialization failed");
        }
        System.setProperty("java.nio.channels.spi.AsynchronousChannelProvider", "test.Missing");
        try {
            AsynchronousChannelProvider.provider();
            throw new AssertionError("unknown provider accepted");
        } catch (ServiceConfigurationError expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        System.clearProperty("java.nio.channels.spi.AsynchronousChannelProvider");
        try {
            AsynchronousChannelProvider.provider();
            throw new AssertionError("erroneous holder initialized twice");
        } catch (NoClassDefFoundError expected) {
            System.out.println("async initialization failed");
        }
    }
}
