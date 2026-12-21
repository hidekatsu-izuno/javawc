package demo;

import java.awt.Dimension;
import java.awt.GraphicsEnvironment;
import java.awt.Insets;

public class BrowserSession {
    public static void main(String[] args) {
        Dimension size = new Dimension();
        size.setSize(8.25, -3.75);
        Insets margin = new Insets(1, 2, 3, 4);
        if (!size.equals(new Dimension(9, -3)) || !margin.equals(margin.clone()))
            throw new AssertionError();
        if (GraphicsEnvironment.isHeadless()) {
            System.out.println("headless " + args[0]);
        } else {
            System.out.println("server " + size.width + " " + margin.left);
        }
    }
}
