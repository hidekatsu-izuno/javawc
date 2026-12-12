package proxy.probe;

import java.lang.module.ModuleDescriptor;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import proxy.api.PublicInterface;

public final class ProxyModuleProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = PublicInterface.class.getClassLoader();
        Module app = ProxyModuleProbe.class.getModule();
        Module base = Object.class.getModule();
        Module library = PublicInterface.class.getModule();
        Class<?> hidden = Class.forName("proxy.internal.HiddenInterface", false, loader);
        InvocationHandler handler = (proxy, method, arguments) -> 42;

        PublicInterface publicProxy = (PublicInterface) Proxy.newProxyInstance(loader,
                new Class<?>[] {PublicInterface.class}, handler);
        Object hiddenInstance = Proxy.newProxyInstance(loader, new Class<?>[] {hidden}, handler);
        Class<?> hiddenProxy = hiddenInstance.getClass();
        Module module = publicProxy.getClass().getModule();
        Module hiddenModule = hiddenProxy.getModule();
        String published = publicProxy.getClass().getPackageName();
        String concealed = hiddenProxy.getPackageName();
        System.out.println("dispatch " + publicProxy.call(null));
        System.out.println("membership " + module.isNamed() + ":" + (module.getClassLoader() == loader)
                + ":" + (module == hiddenModule) + ":" + (module.getLayer() == null));
        System.out.println("packages " + published.equals(module.getName()) + ":" + !concealed.equals(published)
                + ":" + hiddenProxy.getName().startsWith(concealed + "."));
        ModuleDescriptor descriptor = hiddenModule.getDescriptor();
        System.out.println("descriptor " + (descriptor == hiddenModule.getDescriptor())
                + ":" + descriptor.name().equals(hiddenModule.getName())
                + ":" + descriptor.modifiers().contains(ModuleDescriptor.Modifier.SYNTHETIC)
                + ":" + descriptor.packages().contains(published)
                + ":" + descriptor.packages().contains(concealed)
                + ":" + (!descriptor.exports().isEmpty()
                        && descriptor.exports().iterator().next().source().equals(published))
                + ":" + descriptor.requires().iterator().next().name().equals("java.base"));
        System.out.println("exports " + module.isExported(published) + ":" + module.isOpen(published)
                + ":" + hiddenModule.isExported(concealed) + ":" + hiddenModule.isOpen(concealed)
                + ":" + hiddenModule.isExported(concealed, app) + ":" + hiddenModule.isOpen(concealed, base));
        System.out.println("reads " + hiddenModule.canRead(hiddenModule) + ":" + hiddenModule.canRead(library)
                + ":" + hiddenModule.canRead(base) + ":" + hiddenModule.canRead(app) + ":"
                + library.canRead(hiddenModule));
        System.out.println("qualified " + library.isExported("proxy.internal", hiddenModule)
                + ":" + library.isExported("proxy.internal", app)
                + ":" + library.isOpen("proxy.internal", hiddenModule));
        ClassLoader child = new ClassLoader(loader) {};
        Module childModule = Proxy.newProxyInstance(child, new Class<?>[] {PublicInterface.class}, handler)
                .getClass().getModule();
        System.out.println("other-loader " + (module != childModule) + ":" + (childModule.getClassLoader() == child)
                + ":" + library.isExported("proxy.internal", childModule)
                + ":" + !hiddenModule.canRead(childModule));
        Constructor<?> exported = publicProxy.getClass().getConstructor(InvocationHandler.class);
        Constructor<?> inaccessible = hiddenProxy.getDeclaredConstructor(InvocationHandler.class);
        Method hiddenMethod = hiddenProxy.getDeclaredMethod("hidden");
        System.out.println("can-access " + exported.canAccess(null) + ":" + inaccessible.canAccess(null)
                + ":" + hiddenMethod.canAccess(hiddenInstance));
        System.out.println("reflect-access " + exported.trySetAccessible()
                + ":" + (exported.newInstance(handler).getClass() == publicProxy.getClass())
                + ":" + inaccessible.trySetAccessible() + ":" + hiddenMethod.trySetAccessible());
        try {
            inaccessible.newInstance(handler);
        } catch (IllegalAccessException expected) {
            System.out.println("closed-constructor");
        }
        try {
            hiddenMethod.invoke(hiddenInstance);
        } catch (IllegalAccessException expected) {
            System.out.println("closed-method");
        }
    }
}
