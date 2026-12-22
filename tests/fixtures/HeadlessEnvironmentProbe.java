import java.awt.AWTError;
import java.awt.GraphicsEnvironment;
import java.awt.HeadlessException;

public class HeadlessEnvironmentProbe {
    private interface Query {
        Object get();
    }

    private static String display(String value) {
        return value == null ? "<null>" : value.replace("\n", "\\n");
    }

    private static void reject(String label, Query query) {
        try {
            System.out.println(label + "=" + query.get());
        } catch (HeadlessException expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName()
                    + ":" + display(expected.getMessage()));
        }
    }

    public static void main(String[] args) {
        if (args.length != 0) {
            System.setProperty("java.awt.headless", args[0]);
        }
        boolean headless = GraphicsEnvironment.isHeadless();
        System.out.println("headless=" + headless);
        System.setProperty("java.awt.headless", Boolean.toString(!headless));
        System.out.println("cached=" + GraphicsEnvironment.isHeadless());
        System.out.println("details=" + display(new HeadlessException().getMessage()) + ":"
                + display(new HeadlessException("detail").getMessage()));
        try {
            GraphicsEnvironment environment = GraphicsEnvironment.getLocalGraphicsEnvironment();
            System.out.println("environment=" + environment.getClass().getName() + ":"
                    + environment.isHeadlessInstance() + ":"
                    + (environment == GraphicsEnvironment.getLocalGraphicsEnvironment()));
            reject("pointer", () -> java.awt.MouseInfo.getPointerInfo());
            reject("buttons", () -> java.awt.MouseInfo.getNumberOfButtons());
            reject("canvas", () -> new java.awt.Canvas().getMousePosition());
            reject("container", () -> new java.awt.Container().getMousePosition(false));
            reject("devices", () -> environment.getScreenDevices());
            reject("screen", () -> environment.getDefaultScreenDevice());
            reject("center", () -> environment.getCenterPoint());
            reject("bounds", () -> environment.getMaximumWindowBounds());
        } catch (AWTError expected) {
            System.out.println("unavailable=" + expected.getClass().getSimpleName()
                    + ":" + display(expected.getMessage()));
        }
    }
}
