package demo;

import java.applet.Applet;
import java.awt.Color;
import java.awt.Graphics;

public class BrowserCounterApplet extends Applet {
    public void paint(Graphics g) {
        super.paint(g);
        g.setColor(Color.GREEN);
        g.fillRect(getWidth() - 8, getHeight() - 8, 8, 8);
    }
    public void init() {
        System.out.println("init " + getWidth() + "x" + getHeight());
        BrowserCounter.Controls controls = new BrowserCounter.Controls();
        java.awt.Panel previous = new java.awt.Panel();
        StringBuilder log = new StringBuilder();
        java.awt.event.ContainerAdapter observer = new java.awt.event.ContainerAdapter() {
            public void componentRemoved(java.awt.event.ContainerEvent e) {
                if (e.getChild().getParent() != null) throw new AssertionError();
                log.append("-");
            }
            public void componentAdded(java.awt.event.ContainerEvent e) {
                if (e.getChild().getParent() != e.getContainer()) throw new AssertionError();
                log.append("+");
            }
        };
        previous.addContainerListener(observer);
        addContainerListener(observer);
        previous.add(controls);
        add(controls, 0);
        removeContainerListener(observer);
        if (!"+-+".equals(log.toString()) || previous.getComponentCount() != 0 ||
                getComponents()[0] != controls || !isAncestorOf(controls)) throw new AssertionError();
        javax.accessibility.AccessibleContext tree = getAccessibleContext();
        javax.accessibility.AccessibleStateSet states = tree.getAccessibleStateSet();
        if (!states.contains(javax.accessibility.AccessibleState.ACTIVE) ||
                !states.contains(javax.accessibility.AccessibleState.SHOWING) ||
                tree.getAccessibleChildrenCount() != 1 || tree.getAccessibleChild(0) != controls ||
                controls.getAccessibleContext().getAccessibleParent() != this) throw new AssertionError();
    }
    public void start() {
        if (!isActive()) throw new AssertionError();
        System.out.println("start");
    }
    public void stop() {
        if (isActive()) throw new AssertionError();
        System.out.println("stop");
    }
    public void destroy() { System.out.println("destroy"); }
}
