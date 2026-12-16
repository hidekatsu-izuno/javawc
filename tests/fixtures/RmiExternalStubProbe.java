import java.rmi.Naming;
import java.rmi.UnmarshalException;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;

public class RmiExternalStubProbe {
    public static void main(String[] args) throws Exception {
        Registry registry = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[0]));
        if (args.length > 1) {
            try {
                registry.lookup("calc");
                throw new AssertionError("accepted missing or incompatible stub");
            } catch (UnmarshalException expected) {
                System.out.println(expected.getClass().getName());
            }
            return;
        }
        RmiStaticStubProbe.Calc calc = (RmiStaticStubProbe.Calc) registry.lookup("calc");
        System.out.println(calc.getClass().getName());
        System.out.println(calc.scale(21));
        String alias = "//127.0.0.1:" + args[0] + "/copy";
        Naming.bind(alias, calc);
        try {
            RmiStaticStubProbe.Calc copy = (RmiStaticStubProbe.Calc) Naming.lookup(alias);
            System.out.println(calc.equals(copy));
            System.out.println(calc.hashCode() == copy.hashCode());
            System.out.println(copy.scale(-9));
            registry.rebind("copy", copy);
            System.out.println(((RmiStaticStubProbe.Calc) registry.lookup("copy")).scale(3));
        } finally {
            registry.unbind("copy");
        }
    }
}
