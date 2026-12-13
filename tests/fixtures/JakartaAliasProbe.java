import java.lang.reflect.ParameterizedType;
import java.util.List;
import java.util.ServiceLoader;
import javax.ws.rs.example.Widget;

public class JakartaAliasProbe {
    public List<List<Widget[]>> nested;

    public static void main(String[] args) throws Exception {
        ClassLoader loader = JakartaAliasProbe.class.getClassLoader();
        String name = args[0];
        System.out.println(Widget.class.getName());
        System.out.println(new Widget().message());
        Package widgetPackage = Widget.class.getPackage();
        String oldPackage = name.substring(0, name.lastIndexOf('.'));
        System.out.println(widgetPackage != null && loader.getDefinedPackage(oldPackage) == widgetPackage);
        System.out.println(Package.getPackage(oldPackage) == widgetPackage);
        System.out.println(Class.forName("javax.ws.rs.example.Widget") == Widget.class);
        System.out.println(Class.forName(name, false, loader) == Widget.class);
        System.out.println(loader.loadClass(name) == Widget.class);
        System.out.println(Widget.class.getResourceAsStream("Widget.class") != null);
        System.out.println(loader.getResource("javax/ws/rs/example/Widget.class") != null);
        System.out.println(Class.forName("[L" + name + ";") == Widget[].class);
        ParameterizedType outer = (ParameterizedType) JakartaAliasProbe.class.getField("nested").getGenericType();
        ParameterizedType inner = (ParameterizedType) outer.getActualTypeArguments()[0];
        System.out.println(inner.getActualTypeArguments()[0] == Widget[].class);
        System.out.println("javax.ws.rs.example.Widget".equals(name));
        System.out.println(Class.forName("javax.xml.parsers.DocumentBuilder") == javax.xml.parsers.DocumentBuilder.class);
        System.out.println(javax.xml.parsers.DocumentBuilder.class.getName());
        for (Widget provider : ServiceLoader.load(Widget.class)) {
            System.out.println(provider.message());
        }
        if (args.length > 1) {
            System.out.println(Class.forName("javax.annotation.Resource") == jakarta.annotation.Resource.class);
            Package annotations = jakarta.annotation.Resource.class.getPackage();
            System.out.println(annotations != null && loader.getDefinedPackage("javax.annotation") == annotations);
            System.out.println(loader.loadClass("javax.inject.Provider") == jakarta.inject.Provider.class);
            System.out.println(loader.loadClass("javax.servlet.Servlet") == jakarta.servlet.Servlet.class);
            System.out.println(loader.loadClass("javax.json.JsonObject") == jakarta.json.JsonObject.class);
            System.out.println(loader.loadClass("javax.json.stream.JsonCollectors") == jakarta.json.stream.JsonCollectors.class);
            System.out.println(loader.getResourceAsStream("javax/json/stream/JsonCollectors.class") != null);
            System.out.println(loader.getResourceAsStream("javax/annotation/Resource.class") != null);
        }
    }
}
