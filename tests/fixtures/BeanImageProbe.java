package icons;

import java.awt.Image;
import java.beans.SimpleBeanInfo;

public class BeanImageProbe extends SimpleBeanInfo {
    public static void main(String[] args) throws Exception {
        BeanImageProbe info = new BeanImageProbe();
        for (String path : new String[]{"icon.png", "/icons/icon.gif", "/icon.png",
                                        "missing.png", "text.txt", null}) {
            Image image = info.loadImage(path);
            if (image == null) {
                System.out.println(path + " missing");
            } else {
                // The reference toolkit decodes asynchronously on first use.
                for (int i = 0; i < 500 && image.getWidth(null) < 0; i++) {
                    Thread.sleep(10);
                }
                System.out.println(path + " " + image.getWidth(null) + "x" + image.getHeight(null));
            }
        }
    }
}
