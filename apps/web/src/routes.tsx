// Route table. **Add new pages here**: drop a component into `pages/`, add a
// child route below, and link it from `App.tsx`.
import type { RouteObject } from 'react-router'

import { App } from './App'
import { About } from './pages/About'
import { Home } from './pages/Home'

export const routes: RouteObject[] = [
  {
    path: '/',
    element: <App />,
    children: [
      { index: true, element: <Home /> },
      { path: 'about', element: <About /> },
    ],
  },
]
