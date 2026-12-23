package demo;
import java.applet.Applet;
import java.awt.*;
import javax.accessibility.*;

public class BrowserApplet extends Applet {
    private class CounterContext extends AccessibleApplet {}

    private int clicks;
    private Label result;
    protected void processMouseEvent(java.awt.event.MouseEvent e) {
        if (e.getID() == java.awt.event.MouseEvent.MOUSE_CLICKED)
            result.setText("Click " + e.getX() + "," + e.getY() + " button " + e.getButton());
        super.processMouseEvent(e);
    }
    public void init() {
        System.out.println("init");
        int[] changes = {0};
        setStub(new java.applet.AppletStub() {
            public void appletResize(int w, int h) {
                if (getWidth() != w || getHeight() != h) throw new AssertionError();
                changes[0]++;
            }
            public boolean isActive() { return true; }
            public java.net.URL getDocumentBase() { return null; }
            public java.net.URL getCodeBase() { return null; }
            public String getParameter(String name) { return null; }
            public java.applet.AppletContext getAppletContext() { return null; }
        });
        resize(new Dimension(336, 169));
        setSize(340, 170);
        resize(340, 170);
        if (changes[0] != 2) throw new AssertionError("applet resize");
        setStub(null);
        Button b = new Button("Count");
        b.addActionListener(e -> {
            clicks++;
            result.setText(e.getActionCommand() + " " + clicks);
            repaint();
        });
        add(b);
        result = new Label("Waiting");
        add(result);
        AccessibleContext context = getAccessibleContext();
        if (!(context instanceof AccessibleApplet) || context != getAccessibleContext() ||
                context.getAccessibleRole() != AccessibleRole.FRAME) throw new AssertionError();
        if (new CounterContext().getAccessibleRole() != AccessibleRole.FRAME) throw new AssertionError();
        AccessibleStateSet states = context.getAccessibleStateSet();
        if (!states.contains(AccessibleState.ACTIVE) || !states.contains(AccessibleState.ENABLED) ||
                !states.contains(AccessibleState.VISIBLE) || !states.contains(AccessibleState.SHOWING))
            throw new AssertionError();
        states.remove(AccessibleState.ACTIVE);
        if (!context.getAccessibleStateSet().contains(AccessibleState.ACTIVE)) throw new AssertionError();
        if (context.getAccessibleChildrenCount() != 2 || context.getAccessibleChild(0) != b ||
                context.getAccessibleChild(1) != result || context.getAccessibleChild(-1) != null ||
                context.getAccessibleChild(2) != null || context.getAccessibleParent() != null ||
                context.getAccessibleIndexInParent() != -1) throw new AssertionError();
        AccessibleContext button = b.getAccessibleContext();
        if (button.getAccessibleParent() != this || button.getAccessibleIndexInParent() != 0 ||
                button.getAccessibleRole() != AccessibleRole.PUSH_BUTTON ||
                !"Count".equals(button.getAccessibleName())) throw new AssertionError();
        AccessibleComponent component = context.getAccessibleComponent();
        if (component == null || !component.isEnabled() || component.getBounds().width != 340 ||
                component.getSize().height != 170)
            throw new AssertionError();
        remove(result);
        if (result.getAccessibleContext().getAccessibleParent() != null ||
                context.getAccessibleChildrenCount() != 1) throw new AssertionError();
        add(result);
        if (result.getAccessibleContext().getAccessibleIndexInParent() != 1)
            throw new AssertionError();
        context.setAccessibleName("Counter");
        context.setAccessibleDescription("Count clicks and draw a square");
        enableEvents(AWTEvent.MOUSE_EVENT_MASK);
        addKeyListener(new java.awt.event.KeyAdapter() {
            public void keyTyped(java.awt.event.KeyEvent e) {
                result.setText("Typed " + e.getKeyChar());
            }
        });
        component.addFocusListener(new java.awt.event.FocusAdapter() {
            public void focusGained(java.awt.event.FocusEvent e) {
                if (!getAccessibleContext().getAccessibleStateSet().contains(AccessibleState.FOCUSED))
                    throw new AssertionError();
                result.setText("Focus " + hasFocus());
            }
        });
    }
    public void start() { showStatus("Started"); System.out.println("start"); }
    public void paint(Graphics g) {
        g.setColor(clicks == 0 ? Color.RED : Color.BLUE);
        g.fillRect(20, 65, 35, 35);
    }
    public void stop() { System.out.println("stop"); }
    public void destroy() { System.out.println("destroy"); }
}
