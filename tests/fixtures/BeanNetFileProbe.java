import java.beans.*;
import java.net.*;
import java.nio.file.*;

public class BeanNetFileProbe implements Customizer, VetoableChangeListener {
    private Object bean;
    public void setObject(Object value) { bean = value; }
    public void addPropertyChangeListener(PropertyChangeListener listener) {}
    public void removePropertyChangeListener(PropertyChangeListener listener) {}
    public void vetoableChange(PropertyChangeEvent event) throws PropertyVetoException {
        if (event.getSource() == bean) throw new PropertyVetoException("change denied", event);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(BeanInfo.class.getField("ICON_MONO_32x32").getInt(null));
        System.out.println(HttpURLConnection.class.getField("HTTP_NOT_FOUND").getInt(null));
        System.out.println(SocketOptions.class.getField("SO_TIMEOUT").getInt(null));
        System.out.println(java.text.NumberFormat.class.getField("FRACTION_FIELD").getInt(null));
        BeanNetFileProbe target = new BeanNetFileProbe();
        Customizer custom = target;
        custom.setObject(args);
        VetoableChangeListenerProxy proxy = new VetoableChangeListenerProxy("item", target);
        System.out.println(proxy.getPropertyName() + ":" + (proxy.getListener() == target));
        PropertyChangeEvent event = new PropertyChangeEvent(args, "item", "a", "b");
        try {
            proxy.vetoableChange(event);
            throw new AssertionError();
        } catch (PropertyVetoException e) {
            System.out.println(e.getMessage() + ":" + (e.getPropertyChangeEvent() == event));
        }
        for (SocketException e : new SocketException[] {
            new NoRouteToHostException("host"), new PortUnreachableException("port"),
            new NoRouteToHostException(), new PortUnreachableException()
        }) System.out.println(e.getClass().getName() + ":" + e.getMessage());
        System.out.println(new NetPermission("*").implies(new NetPermission("getProxySelector", "")));
        System.out.println(new LinkPermission("hard").implies(new LinkPermission("symbolic", null)));
        try {
            new LinkPermission("soft");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) { System.out.println("invalid name"); }
        try {
            new LinkPermission("hard", "read");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) { System.out.println("invalid action"); }
        System.out.println(DirectoryStream.class.isAssignableFrom(SecureDirectoryStream.class));
        System.out.println(SecureDirectoryStream.class.getDeclaredMethods().length);
        IllegalStateException closed = new ClosedDirectoryStreamException();
        System.out.println(closed.getClass().getName());
    }
}
