// Layout shell: navigation + an <Outlet> for the routed page. Kept free of
// page content so `routes.tsx` stays the single place pages are registered.
import { NavLink, Outlet } from 'react-router'

const navClass = ({ isActive }: { isActive: boolean }) =>
  `font-semibold hover:text-blue-600 ${isActive ? 'text-blue-600' : ''}`

export function App() {
  return (
    <div className="min-h-screen bg-gray-50 text-gray-900">
      <nav className="flex gap-6 border-b border-gray-200 bg-white px-6 py-4">
        <NavLink to="/" end className={navClass}>
          Home
        </NavLink>
        <NavLink to="/about" className={navClass}>
          About
        </NavLink>
      </nav>
      <main className="mx-auto max-w-2xl p-6">
        <Outlet />
      </main>
    </div>
  )
}
