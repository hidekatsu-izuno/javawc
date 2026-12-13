import jakarta.annotation.Generated;
import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.annotation.Priority;
import jakarta.annotation.Resource;
import jakarta.annotation.Resources;
import jakarta.annotation.security.DeclareRoles;
import jakarta.annotation.security.DenyAll;
import jakarta.annotation.security.PermitAll;
import jakarta.annotation.security.RolesAllowed;
import jakarta.annotation.security.RunAs;
import jakarta.annotation.sql.DataSourceDefinitions;
import jakarta.annotation.sql.DataSourceDefinition;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import jakarta.inject.Scope;
import jakarta.inject.Singleton;
import java.lang.annotation.Repeatable;

@Singleton
@Named
@Priority(20)
@DeclareRoles({"admin", "reader"})
@Resources({@Resource(name = "primary"),
@Resource(name = "secondary", type = String.class, shareable = false,
          authenticationType = Resource.AuthenticationType.APPLICATION)})
@DataSourceDefinition(name = "db", className = "example.Driver")
public class JakartaCoreProbe {
    @Inject @Named("message") String message;
    @PostConstruct @RolesAllowed("admin") public void start() {}
    @PreDestroy public void stop() {}

    public static void main(String[] args) throws Exception {
        for (Class<?> type : new Class<?>[]{Generated.class, PostConstruct.class, PreDestroy.class,
                Priority.class, Resource.class, Resources.class, Resource.AuthenticationType.class,
                DeclareRoles.class, DenyAll.class, PermitAll.class, RolesAllowed.class, RunAs.class,
                DataSourceDefinition.class, DataSourceDefinitions.class, Inject.class, Named.class,
                Provider.class, Qualifier.class, Scope.class, Singleton.class}) {
            System.out.println(type.isAnnotation() + " " + type.isEnum() + " " + type.isInterface());
            // On javawc the legacy caller sees a canonical Jakarta Class. Rebuild
            // the requested name at runtime to exercise lookup outside the pool.
            String name = type.getName();
            String requested = (args.length == 0 ? "jakarta" : "javax") + name.substring(name.indexOf('.'));
            ClassLoader loader = JakartaCoreProbe.class.getClassLoader();
            System.out.println(loader.loadClass(requested) == type);
            System.out.println(Class.forName("[L" + requested + ";").getComponentType() == type);
            System.out.println(loader.getResource(requested.replace('.', '/') + ".class") != null);
        }
        Class<?> c = JakartaCoreProbe.class;
        System.out.println(c.getAnnotation(Priority.class).value());
        System.out.println(c.getAnnotation(DeclareRoles.class).value()[1]);
        Resource[] resources = c.getAnnotation(Resources.class).value();
        if (args.length == 0) {
            System.out.println(jakarta.annotation.Nonnull.class.isAnnotation());
            System.out.println(jakarta.annotation.Nullable.class.isAnnotation());
            System.out.println(Resource.class.getAnnotation(Repeatable.class).value() == Resources.class);
            System.out.println(c.getAnnotationsByType(Resource.class).length);
        }
        System.out.println(resources.length);
        for (Resource r : resources) {
            System.out.println(r.name() + " " + r.type().getName() + " " + r.shareable());
            System.out.println(r.authenticationType().name());
        }
        DataSourceDefinition db = c.getAnnotation(DataSourceDefinition.class);
        System.out.println(db.name() + " " + db.serverName() + " " + db.transactional());
        System.out.println(db.maxPoolSize() + " " + db.properties().length);
        System.out.println(c.getMethod("start").isAnnotationPresent(PostConstruct.class));
        System.out.println(c.getMethod("stop").isAnnotationPresent(PreDestroy.class));
        System.out.println(c.getMethod("start").getAnnotation(RolesAllowed.class).value()[0]);
        System.out.println(c.getDeclaredField("message").isAnnotationPresent(Inject.class));
        System.out.println(c.getDeclaredField("message").getAnnotation(Named.class).value());
        System.out.println(c.getAnnotation(Named.class).value().length());
        System.out.println(Named.class.isAnnotationPresent(Qualifier.class));
        System.out.println(Singleton.class.isAnnotationPresent(Scope.class));
        Provider<String> provider = () -> "value";
        System.out.println(provider.get());
        System.out.println(Resource.class.getMethod("shareable").getDefaultValue());
        System.out.println(Resource.class.getResourceAsStream("Resource.class") != null);
    }
}
