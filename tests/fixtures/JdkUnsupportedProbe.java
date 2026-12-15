import com.sun.nio.file.ExtendedCopyOption;
import com.sun.nio.file.ExtendedOpenOption;
import com.sun.nio.file.ExtendedWatchEventModifier;
import com.sun.nio.file.SensitivityWatchEventModifier;
import java.nio.file.CopyOption;
import java.nio.file.OpenOption;
import java.nio.file.WatchEvent;
import sun.misc.Signal;
import sun.misc.SignalHandler;
import sun.misc.Unsafe;
import sun.reflect.ReflectionFactory;

@SuppressWarnings("removal")
public class JdkUnsupportedProbe {
    static class WithHook implements java.io.Serializable {
        static int initialized = 1;
        int restored;
        private void readObjectNoData() { restored = 7; }
    }

    public static class External implements java.io.Externalizable {
        public External() {}
        public void readExternal(java.io.ObjectInput in) {}
        public void writeExternal(java.io.ObjectOutput out) {}
    }

    private static void options() {
        for (ExtendedCopyOption option : ExtendedCopyOption.values()) {
            CopyOption copy = option;
            System.out.println("copy " + option.name() + " " + (ExtendedCopyOption.valueOf(option.name()) == copy));
        }
        for (ExtendedOpenOption option : ExtendedOpenOption.values()) {
            OpenOption open = option;
            System.out.println("open " + option.name() + " " + (ExtendedOpenOption.valueOf(option.name()) == open));
        }
        for (ExtendedWatchEventModifier option : ExtendedWatchEventModifier.values()) {
            WatchEvent.Modifier modifier = option;
            System.out.println("watch " + modifier.name() + " " + (option == ExtendedWatchEventModifier.FILE_TREE));
        }
        for (SensitivityWatchEventModifier option : SensitivityWatchEventModifier.values()) {
            System.out.println("sensitivity " + option.name() + " " + option.sensitivityValueInSeconds());
        }
    }

    private static volatile int delivered;
    private static class Receiver implements SignalHandler {
        public void handle(Signal signal) { delivered = signal.getNumber(); }
    }

    private static void handler() throws InterruptedException {
        Signal signal = new Signal("USR2");
        Receiver receiver = new Receiver();
        SignalHandler original = Signal.handle(signal, receiver);
        try {
            Signal.raise(signal);
            for (int i = 0; i < 100 && delivered == 0; i++) Thread.sleep(10);
            System.out.println("delivered " + delivered);
            System.out.println("replaced " + (Signal.handle(signal, SignalHandler.SIG_IGN) == receiver));
            System.out.println("restored " + (Signal.handle(signal, receiver) == SignalHandler.SIG_IGN));
        } finally {
            Signal.handle(signal, original);
        }
    }

    private static void signals() {
        System.out.println("aliases " + new Signal("CLD").getNumber() + " " + new Signal("POLL").getNumber());
        Signal interrupt = new Signal("INT");
        Signal terminate = new Signal("TERM");
        for (Signal signal : new Signal[] { interrupt, terminate }) {
            System.out.println(signal.getName() + " " + signal.getNumber() + " "
                    + signal.hashCode() + " " + signal.toString() + " "
                    + signal.equals(new Signal(signal.getName())) + " " + signal.equals(interrupt)
                    + " " + signal.equals(null) + " " + signal.equals(signal.getName()));
        }
        try {
            new Signal("NO_SUCH_SIGNAL");
            throw new AssertionError("accepted an invalid signal");
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid signal rejected");
        }
    }

    public static void main(String[] args) throws Throwable {
        options();
        signals();
        handler();
        System.out.println("layout " + Unsafe.ADDRESS_SIZE + " " + Unsafe.ARRAY_BYTE_BASE_OFFSET
                + " " + Unsafe.ARRAY_LONG_INDEX_SCALE + " " + Unsafe.ARRAY_OBJECT_INDEX_SCALE);
        try {
            Unsafe.getUnsafe();
            throw new AssertionError("application accessed Unsafe");
        } catch (SecurityException expected) {
            System.out.println("Unsafe access denied");
        }
        ReflectionFactory factory = ReflectionFactory.getReflectionFactory();
        System.out.println("static " + factory.hasStaticInitializerForSerialization(WithHook.class)
                + " " + factory.hasStaticInitializerForSerialization(JdkUnsupportedProbe.class));
        System.out.println("hook " + (factory.readObjectNoDataForSerialization(WithHook.class) != null)
                + " " + (factory.readObjectNoDataForSerialization(JdkUnsupportedProbe.class) != null));
        WithHook target = new WithHook();
        factory.readObjectNoDataForSerialization(WithHook.class).invokeExact(target);
        System.out.println("invoked " + target.restored);
        System.out.println("external " + (factory.newConstructorForExternalization(External.class)
                .newInstance() instanceof External));
        System.out.println("optional " + factory.newOptionalDataExceptionForSerialization(true).eof
                + " " + factory.newOptionalDataExceptionForSerialization(false).eof);
        System.out.println("singleton " + (factory != null && factory == ReflectionFactory.getReflectionFactory()));
    }
}
