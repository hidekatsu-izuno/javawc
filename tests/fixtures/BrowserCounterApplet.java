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
        add(new BrowserCounter.Controls());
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
