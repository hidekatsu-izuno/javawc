package example;

interface Required {}

public class BootInterfaceProbe implements Required {
    static {
        System.out.println("unexpected initialization");
    }

    public static void main(String[] args) {
        System.out.println("unexpected invocation");
    }
}
